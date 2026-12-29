//! The ink on a drawbar is about half a pixel wide in the idle view.
//! Rasterize the Blender outlines once in rail coordinates. Mipmaps
//! preserve their coverage on the moving parts, even far from the camera.
//! The original triangles remain available to picking and software drawing.
use super::*;

pub(super) const WIDTH: usize = 4096;
pub(super) const HEIGHT: usize = 512;

type Uv = [f32; 2];
pub(super) struct Print {
    pub(super) uv: Vec<Uv>,
    pub(super) coverage: Vec<u8>,
    pub(super) indices: Vec<u32>,
}
fn coord(p: &Surface) -> Uv {
    // Inverse of art/organ.py's rail(). Fit the numbers between the
    // switches and below the stationary footage markings.
    let [x, y, z] = p.xyz;
    let (s, c) = 0.62f32.sin_cos();
    let along = (y - 0.039) * c + (z - 0.821) * s;
    let offset = match p.finish[2] as u8 {
        12 | 15 => 0.086,
        _ => 0.,
    };
    [0.5 + 0.875 * x, 0.5 + 7. * (along - offset - 0.062)]
}
fn triangle(coverage: &mut [u8], corners: [Uv; 3]) {
    let v = corners.map(|[x, y]| [x * WIDTH as f32, y * HEIGHT as f32]);
    let span = |k: usize, limit: usize| {
        let q = v.map(|p| p[k]);
        let min = q.into_iter().fold(f32::INFINITY, f32::min);
        let max = q.into_iter().fold(f32::NEG_INFINITY, f32::max);
        (min.floor() as usize)..(max.ceil() as usize).min(limit)
    };
    // Four coverage bits per texel. Combine faces before averaging
    // so the lettering has no seams along its internal diagonals.
    let inside = |x: f32, y: f32| {
        (0..3).all(|i| {
            let [ax, ay] = v[i];
            let [bx, by] = v[(i + 1) % 3];
            (bx - ax) * (y - ay) >= (by - ay) * (x - ax)
        })
    };
    for y in span(1, HEIGHT) {
        for x in span(0, WIDTH) {
            let mask = &mut coverage[y * WIDTH + x];
            for (bit, [s, t]) in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]]
                .into_iter()
                .enumerate()
            {
                if inside(x as f32 + s, y as f32 + t) {
                    *mask |= 1 << bit;
                }
            }
        }
    }
}
pub(super) fn rasterize(model: &Model) -> Print {
    let mut coverage = vec![0u8; WIDTH * HEIGHT];
    let uv: Vec<_> = model.rest.iter().map(coord).collect();
    let mut indices = model.indices.clone();
    for face in indices.as_chunks_mut::<3>().0 {
        if matches!(model.rest[face[0] as usize].finish[2] as u8, 11 | 12) {
            triangle(&mut coverage, face.map(|i| uv[i as usize]));
            // Keep index ranges shared between both renderers.
            face.fill(0);
        }
    }
    for pixel in &mut coverage {
        *pixel = (pixel.count_ones() * 255 / 4) as u8;
    }
    Print {
        uv,
        coverage,
        indices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawbar_prints_eight_separate_figures() {
        let model = Model::read();
        let print = rasterize(&model);
        assert_eq!(print.indices.len(), model.indices.len());
        // Every piece of type is printed on the supporting material
        // once. The unfiltered faces must not survive the GPU upload.
        for &i in &print.indices {
            assert!(!matches!(model.rest[i as usize].finish[2] as u8, 11 | 12));
        }
        let mut ink = vec![false; HEIGHT];
        for id in STOPS..TABS {
            let mut min = WIDTH;
            let mut max = 0;
            for i in model.parts[id].points.clone() {
                if model.rest[i].finish[2] == 12. {
                    let [u, v] = print.uv[i];
                    assert!((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v));
                    min = min.min((u * WIDTH as f32) as usize);
                    max = max.max((u * WIDTH as f32) as usize);
                }
            }
            assert!(min < max);
            for (on, line) in ink.iter_mut().zip(print.coverage.as_chunks::<WIDTH>().0) {
                *on = line[min..=max].iter().any(|&a| a > 64);
            }
            // The final band above the numbers is the footage marking.
            let bands = ink.windows(2).filter(|p| !p[0] && p[1]).count();
            assert_eq!(bands, 9, "drawbar {}", id - STOPS);
        }
    }
}
