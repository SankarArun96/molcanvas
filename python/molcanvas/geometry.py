def centroid(points):
    if not points:
        raise ValueError("no points")
    return [sum(p[i] for p in points) / len(points) for i in range(3)]
