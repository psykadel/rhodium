//! A sharp's front and flanks can emerge from behind either natural.
//! Project the isolated material once in the key's rest pose. During travel
//! its texture coordinates stay attached to the lever, including on the CPU.
use super::*;

// Reserve a narrow strip below the live projection for the 36 isolated
// patches. The packer checks that both complete keyboards fit.
pub(super) const HEIGHT: usize = Y + 512;

pub(super) struct Ebony {
    pub dest: [usize; 2],
    pub size: [usize; 2],
    from: [usize; 2],
    pub pixels: Vec<u32>,
}

impl Ebony {
    // Keep the baked shadow on a stationary sharp, but reject bright
    // remnants of the previous neighbour in either contact pass.
    pub fn contact(&self, j: usize, colour: u32) -> u32 {
        if (colour >> 8) & 255 > 128 {
            self.sample(j)
        } else {
            colour
        }
    }

    pub fn sample(&self, j: usize) -> u32 {
        let [x, y] = self.from;
        self.pixels[(j / X - y) * self.size[0] + j % X - x]
    }

    pub fn coords(&self, [u, v, q]: Vertex) -> Vertex {
        [
            u - self.from[0] as f32 + self.dest[0] as f32,
            v - self.from[1] as f32 + self.dest[1] as f32,
            q,
        ]
    }
}

pub(super) fn prepare(stage: &mut Stage) {
    let start = if stage.grand { lid::COLUMNS } else { 0 };
    let mut cursor = [start, Y];
    let mut row = 0;
    for edge in &stage.edges {
        if edge.right != edge.left + 2 {
            continue;
        }
        let id = edge.left + 1;
        let p = &mut stage.parts[id];
        // The contact bake with both naturals down exposes the front of
        // the raised sharp. Reject samples beyond the silhouette or under
        // the adjacent keytops, including antialiasing from the ivory.
        let LightMap { x, y, w, h, .. } = p.contact;
        let shade = 0xff131212;
        let top = p.xyz.iter().map(|v| v[2]).fold(f32::NEG_INFINITY, f32::max);
        let mut pixels = vec![0; w * h];
        raster(&p.uv, &p.faces, |j, depth, tri, weights| {
            let z = tri
                .into_iter()
                .zip(weights)
                .map(|(i, a)| p.xyz[i][2] * a)
                .sum::<f32>()
                / depth;
            let mm = (top - z) * 1000.;
            let source = stage.original[j];
            let side = edge.sample(j, 0.).unwrap_or(source);
            let c = blend(source, side, ((mm - 7.) * 0.3).clamp(0., 1.));
            let lum = ((c >> 8) & 255) as f32;
            let highlight = 1. - ((mm - 1.) / 2.).clamp(0., 1.);
            let limit = 98. + 60. * highlight;
            let mut colour = if lum > limit {
                blend(shade, c, limit / lum)
            } else {
                c
            };
            // The last few millimetres are in the shadow of the slot.
            colour = blend(colour, shade, ((mm - 10.) / 8.).clamp(0., 1.));
            pixels[(j / X - y) * w + j % X - x] = colour;
        });
        // Antialiasing in Cycles sees the nearby ivory at the silhouette.
        // Borrow the inward colour there, then extend by one texel so the
        // GPU's bilinear footprint cannot reach a different surface.
        for smooth_edges in [true, false] {
            let src = pixels.clone();
            for j in w + 1..src.len() - w - 1 {
                if (src[j] != 0) != smooth_edges {
                    continue;
                }
                let adjacent = [j - 1, j + 1, j - w, j + w];
                if smooth_edges && adjacent.iter().all(|&k| src[k] != 0) {
                    continue;
                }
                let mut sum = 0u32;
                let mut n = 0;
                for k in adjacent {
                    let c = src[k];
                    if c != 0 {
                        n += 1;
                        sum += (c >> 8) & 255;
                    }
                }
                if let Some(value) = sum.checked_div(n) {
                    let avg = 0xff000000 | (value * 0x10101);
                    pixels[j] = if smooth_edges {
                        blend(src[j], avg, 0.72)
                    } else {
                        avg
                    };
                }
            }
        }
        if cursor[0] + w > X {
            cursor = [start, cursor[1] + row];
            row = 0;
        }
        assert!(cursor[1] + h <= HEIGHT && cursor[0] + w <= X);
        p.ebony = Some(Ebony {
            dest: cursor,
            from: [x, y],
            size: [w, h],
            pixels,
        });
        cursor[0] += w;
        row = row.max(h);
    }
}
