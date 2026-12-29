//! Offscreen framebuffer and GL state isolation around PyMOL drawing.
use glow::HasContext;
use std::ffi::{c_void, CStr};

const GL_ALL_ATTRIB_BITS: u32 = 0xFFFF_FFFF;
const GL_CLIENT_ALL_ATTRIB_BITS: u32 = 0xFFFF_FFFF;
const GL_MODELVIEW: u32 = 0x1700;
const GL_PROJECTION: u32 = 0x1701;
const GL_TEXTURE: u32 = 0x1702;
const GL_MATRIX_MODE: u32 = 0x0BA0;

/// Compatibility-profile entry points that glow does not expose.
struct Legacy {
    push_attrib: unsafe extern "system" fn(u32),
    pop_attrib: unsafe extern "system" fn(),
    push_client: unsafe extern "system" fn(u32),
    pop_client: unsafe extern "system" fn(),
    matrix_mode: unsafe extern "system" fn(u32),
    push_matrix: unsafe extern "system" fn(),
    pop_matrix: unsafe extern "system" fn(),
}

pub struct Viewport {
    legacy: Legacy,
    fbo: glow::Framebuffer,
    pub color: glow::Texture,
    depth: glow::Renderbuffer,
    pub size: (i32, i32),
}

impl Viewport {
    /// # Safety
    /// A Compatibility context must be current, and `load` must resolve its symbols.
    pub unsafe fn new(gl: &glow::Context, load: impl Fn(&CStr) -> *const c_void) -> Result<Self, String> {
        macro_rules! func {
            ($name:literal) => {{
                let p = load($name);
                if p.is_null() {
                    return Err(format!("missing GL function {:?}", $name));
                }
                std::mem::transmute(p)
            }};
        }
        let legacy = Legacy {
            push_attrib: func!(c"glPushAttrib"),
            pop_attrib: func!(c"glPopAttrib"),
            push_client: func!(c"glPushClientAttrib"),
            pop_client: func!(c"glPopClientAttrib"),
            matrix_mode: func!(c"glMatrixMode"),
            push_matrix: func!(c"glPushMatrix"),
            pop_matrix: func!(c"glPopMatrix"),
        };
        let mut v = Self {
            legacy,
            fbo: gl.create_framebuffer()?,
            color: gl.create_texture()?,
            depth: gl.create_renderbuffer()?,
            size: (0, 0),
        };
        v.resize(gl, (1, 1))?;
        Ok(v)
    }

    /// Returns true if the storage was reallocated.
    pub unsafe fn resize(&mut self, gl: &glow::Context, size: (i32, i32)) -> Result<bool, String> {
        if size == self.size {
            return Ok(false);
        }
        let (w, h) = size;
        gl.bind_texture(glow::TEXTURE_2D, Some(self.color));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA,
            glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        for p in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, p, glow::LINEAR as i32);
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(self.depth));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH24_STENCIL8, w, h);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.color), 0);
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_STENCIL_ATTACHMENT, glow::RENDERBUFFER, Some(self.depth));
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            return Err(format!("incomplete framebuffer: {status:#x}"));
        }
        self.size = size;
        Ok(true)
    }

    /// Run `draw` with the FBO bound, then restore the host's GL state.
    pub unsafe fn render<T>(&self, gl: &glow::Context, draw: impl FnOnce() -> T) -> T {
        let l = &self.legacy;
        let program = gl.get_parameter_program(glow::CURRENT_PROGRAM);
        let vao = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
        let buffer = gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING);
        let active = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
        let mode = gl.get_parameter_i32(GL_MATRIX_MODE) as u32;
        (l.push_attrib)(GL_ALL_ATTRIB_BITS);
        (l.push_client)(GL_CLIENT_ALL_ATTRIB_BITS);
        for m in [GL_MODELVIEW, GL_PROJECTION, GL_TEXTURE] {
            (l.matrix_mode)(m);
            (l.push_matrix)();
        }
        // PyMOL expects the fixed-function defaults, not egui's leftovers.
        gl.use_program(None);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::BLEND);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
        gl.viewport(0, 0, self.size.0, self.size.1);

        let out = draw();

        // Make the image opaque so egui does not blend it with the window.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
        gl.disable(glow::SCISSOR_TEST);
        gl.color_mask(false, false, false, true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        for m in [GL_MODELVIEW, GL_PROJECTION, GL_TEXTURE] {
            (l.matrix_mode)(m);
            (l.pop_matrix)();
        }
        (l.matrix_mode)(mode);
        (l.pop_client)();
        (l.pop_attrib)();
        gl.use_program(program);
        gl.bind_vertex_array(vao);
        gl.bind_buffer(glow::ARRAY_BUFFER, buffer);
        gl.active_texture(active);
        // Drain errors raised by legacy calls so egui does not report them.
        for _ in 0..16 {
            if gl.get_error() == glow::NO_ERROR {
                break;
            }
        }
        out
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        gl.delete_texture(self.color);
        gl.delete_renderbuffer(self.depth);
    }
}
