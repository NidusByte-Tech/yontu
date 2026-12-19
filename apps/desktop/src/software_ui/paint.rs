//! Rasterize egui's premultiplied sRGBA meshes into a softbuffer RGB surface.
use super::egui::{
    self, Color32, TextureId, TexturesDelta,
    epaint::{Primitive, Vertex},
};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(super) struct Painter(HashMap<TextureId, Arc<egui::ColorImage>>);

impl Painter {
    pub fn update(&mut self, delta: &TexturesDelta) {
        for (id, patch) in &delta.set {
            let image = match &patch.image {
                egui::ImageData::Color(c) => c.clone(),
                egui::ImageData::Font(f) => egui::ColorImage {
                    size: f.size,
                    pixels: f.srgba_pixels(None).collect(),
                }
                .into(),
            };
            if let Some([x, y]) = patch.pos {
                let dst = Arc::make_mut(self.0.get_mut(id).unwrap());
                for (row, line) in image.pixels.chunks(image.width()).enumerate() {
                    let start = (row + y) * dst.width() + x;
                    dst.pixels[start..start + line.len()].copy_from_slice(line);
                }
            } else {
                self.0.insert(*id, image);
            }
        }
    }

    pub fn free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.0.remove(id);
        }
    }

    pub fn draw(
        &self,
        pixels: &mut [u32],
        width: usize,
        scale: f32,
        shapes: &[egui::ClippedPrimitive],
    ) {
        pixels.fill(0);
        let height = pixels.len() / width;
        for shape in shapes {
            let Primitive::Mesh(mesh) = &shape.primitive else {
                continue;
            };
            let tex = &self.0[&mesh.texture_id];
            let r = shape.clip_rect;
            let clip = [
                (r.min.x * scale).round() as usize,
                (r.min.y * scale).round() as usize,
                width.min((r.max.x * scale).round() as usize),
                height.min((r.max.y * scale).round() as usize),
            ];
            for tri in mesh.indices.as_chunks::<3>().0 {
                let vertices = tri.map(|i| mesh.vertices[i as usize]);
                triangle(pixels, width, scale, clip, tex, vertices);
            }
        }
    }
}

fn channels(c: Color32) -> [f32; 4] {
    c.to_array().map(f32::from)
}

fn sample(tex: &egui::ColorImage, u: f32, v: f32) -> [f32; 4] {
    let x = (u * tex.width() as f32 - 0.5).clamp(0., (tex.width() - 1) as f32);
    let y = (v * tex.height() as f32 - 0.5).clamp(0., (tex.height() - 1) as f32);
    let (i, j) = (x as usize, y as usize);
    let (right, bottom) = ((i + 1).min(tex.width() - 1), (j + 1).min(tex.height() - 1));
    let a = channels(tex[(i, j)]);
    let b = channels(tex[(right, j)]);
    let c = channels(tex[(i, bottom)]);
    let d = channels(tex[(right, bottom)]);
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * x.fract();
        let low = c[k] + (d[k] - c[k]) * x.fract();
        (top + (low - top) * y.fract()) / 255.
    })
}

fn blend(dst: &mut u32, rgba: [f32; 4]) {
    let remaining = 1. - rgba[3] / 255.;
    let channel = |k: usize, shift: u32| {
        let old = ((*dst >> shift) & 255) as f32;
        ((rgba[k] + old * remaining + 0.5).min(255.) as u32) << shift
    };
    *dst = channel(0, 16) | channel(1, 8) | channel(2, 0);
}

fn triangle(
    dst: &mut [u32],
    width: usize,
    scale: f32,
    clip: [usize; 4],
    tex: &egui::ColorImage,
    mut vertices: [Vertex; 3],
) {
    // Four fractional bits and the top-left rule keep adjacent triangles
    // from blending a shared edge twice, even under fractional DPI scaling.
    let mut points = vertices.map(|v| {
        [
            (v.pos.x * scale * 16.).round() as i64,
            (v.pos.y * scale * 16.).round() as i64,
        ]
    });
    let edge = |[x, y]: [i64; 2], [u, v]: [i64; 2], [a, b]: [i64; 2]| {
        (u - x) * (b - y) - (v - y) * (a - x)
    };
    let area = edge(points[0], points[1], points[2]);
    if area == 0 {
        return;
    }
    if area < 0 {
        points.swap(1, 2);
        vertices.swap(1, 2);
    }
    let bound = |axis: usize| {
        let coords = points.map(|p| p[axis]);
        let min = coords.into_iter().min().unwrap().max(0) as usize / 16;
        let max = (coords.into_iter().max().unwrap().max(0) as usize).div_ceil(16);
        (min.max(clip[axis]), max.min(clip[axis + 2]))
    };
    let (left, right) = bound(0);
    let (top, bottom) = bound(1);
    if left >= right || top >= bottom {
        return;
    }
    let [a, b, c] = points;
    let edges = [(b, c), (c, a), (a, b)];
    let step = edges.map(|(p, q)| 16 * (p[1] - q[1]));
    let bias = edges.map(|(p, q)| i64::from(q[1] > p[1] || (q[1] == p[1] && q[0] < p[0])));
    let colors = vertices.map(|v| channels(v.color));
    let uniform = colors[0] == colors[1] && colors[0] == colors[2];
    let textured = vertices.iter().any(|v| v.uv != egui::epaint::WHITE_UV);
    let solid = uniform && !textured && colors[0][3] == 255.;
    let mut packed = 0;
    if solid {
        blend(&mut packed, colors[0]);
    }
    let inv = 1. / area.abs() as f32;
    for y in top..bottom {
        let pos = [left as i64 * 16 + 8, y as i64 * 16 + 8];
        let mut w = edges.map(|(p, q)| edge(p, q, pos));
        // Intersect each edge's half-plane with this scanline. Large panels
        // can then use a contiguous fill instead of testing every pixel.
        let (mut start, mut end) = (0, (right - left) as i64);
        for k in 0..3 {
            let d = w[k] - bias[k];
            match step[k] {
                s if s > 0 => start = start.max(-d.div_euclid(s)),
                s if s < 0 => end = end.min(d.div_euclid(-s) + 1),
                _ if d < 0 => end = 0,
                _ => {}
            }
        }
        if start >= end {
            continue;
        }
        let base = y * width + left;
        let span = &mut dst[base + start as usize..base + end as usize];
        if solid {
            span.fill(packed);
            continue;
        }
        for k in 0..3 {
            w[k] += step[k] * start;
        }
        for pixel in span {
            let [u, v, t] = w.map(|value| value as f32 * inv);
            let mut color = if uniform {
                colors[0]
            } else {
                std::array::from_fn(|k| colors[0][k] * u + colors[1][k] * v + colors[2][k] * t)
            };
            if textured {
                let uv = vertices[0].uv.to_vec2() * u
                    + vertices[1].uv.to_vec2() * v
                    + vertices[2].uv.to_vec2() * t;
                let texel = sample(tex, uv.x, uv.y);
                for k in 0..4 {
                    color[k] *= texel[k];
                }
            }
            blend(pixel, color);
            for k in 0..3 {
                w[k] += step[k];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_diagonal_blends_once_and_respects_clip() {
        let tex = egui::ColorImage::new([1, 1], Color32::WHITE);
        let v = |x, y| Vertex {
            pos: egui::pos2(x, y),
            uv: egui::epaint::WHITE_UV,
            color: Color32::from_rgba_premultiplied(128, 128, 128, 128),
        };
        let mut pixels = [0; 36];
        let a = v(0., 0.);
        let b = v(4., 0.);
        let c = v(4., 4.);
        let d = v(0., 4.);
        for tri in [[a, b, c], [d, c, a]] {
            triangle(&mut pixels, 6, 1.5, [1, 1, 5, 5], &tex, tri);
        }
        for (i, pixel) in pixels.into_iter().enumerate() {
            let inside = (1..5).contains(&(i % 6)) && (1..5).contains(&(i / 6));
            assert_eq!(pixel, if inside { 0x808080 } else { 0 });
        }
    }
    #[test]
    fn incremental_atlas_update_and_release() {
        let id = TextureId::default();
        let mut painter = Painter::default();
        let mut delta = TexturesDelta::default();
        let patch = egui::ColorImage::new([1, 1], Color32::WHITE);
        delta.set.push((
            id,
            egui::epaint::ImageDelta::full(
                egui::ColorImage::new([2, 2], Color32::BLACK),
                Default::default(),
            ),
        ));
        delta.set.push((
            id,
            egui::epaint::ImageDelta::partial([1, 1], patch, Default::default()),
        ));
        painter.update(&delta);
        assert_eq!(sample(&painter.0[&id], 0.5, 0.5), [0.25, 0.25, 0.25, 1.]);
        delta.free.push(id);
        painter.free(&delta);
        assert!(painter.0.is_empty());
    }
}
