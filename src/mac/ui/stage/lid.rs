//! The rest photograph includes the props in front of the lid, plate and
//! strings. Those surfaces need their own lighting when the view moves.
//! The two props also overlap each other, so each gets its own projection.
use super::*;

const DATA: &[u8] = include_bytes!("../../../../assets/c5-lid.rgb");
// Transpose the long, narrow projections into the unused end of the atlas.
// Starting at column zero clamps the cut-off top of the Manual camera.
pub(super) const COLUMNS: usize = 832;

pub(super) struct Patch {
    pub at: [usize; 2],
    pub size: [usize; 2],
    pub pixels: Vec<u32>,
}

pub(super) struct Prop {
    pub origin: Vertex,
    from: [usize; 2],
    row: usize,
}

impl Prop {
    pub fn coords(&self, [u, v, q]: Vertex) -> Vertex {
        [
            v - self.from[1] as f32,
            u - self.from[0] as f32 + self.row as f32,
            q,
        ]
    }
}

pub(super) struct Maps {
    pub props: [Prop; 2],
    pub isolated: Patch,
    pub background: Patch,
}

fn colour([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([b, g, r, 255])
}

pub(super) fn prepare(stage: &Stage) -> Maps {
    let mut header = Reader(DATA);
    assert_eq!(header.int(), u32::from_le_bytes(*b"LID1") as usize);
    let offsets = [header.int(), header.int()];
    let mut r = Reader(&DATA[offsets[stage.camera]..]);
    let mut row = Y;
    let mut backing = None;
    let mut pixels = Vec::new();
    let props = std::array::from_fn(|_| {
        let origin = r.xyz();
        let (x, y, w, h) = (r.int(), r.int(), r.int(), r.int());
        // The long prop's bounding rectangle includes the folded prop.
        // Keep the original image everywhere outside the two silhouettes.
        let patch = backing.get_or_insert_with(|| Patch {
            at: [x, y],
            size: [w, h],
            pixels: (y..y + h)
                .flat_map(|j| &stage.original[j * X + x..j * X + x + w])
                .copied()
                .collect(),
        });
        let [bx, by] = patch.at;
        let [width, height] = patch.size;
        assert!(x >= bx && y >= by && x + w <= bx + width && y + h <= by + height);
        assert!(h <= COLUMNS && row + w <= ebony::HEIGHT);
        pixels.resize((row + w - Y) * COLUMNS, 0xff000000);
        for j in 0..h {
            let (start, count) = (r.int(), r.int());
            let (span, tail) = r.0.split_at(6 * count);
            r.0 = tail;
            for (i, &[br, bg, bb, pr, pg, pb]) in span.as_chunks::<6>().0.iter().enumerate() {
                let u = start + i;
                patch.pixels[(y + j - by) * width + u - bx] = colour([br, bg, bb]);
                pixels[(row - Y + u - x) * COLUMNS + j] = colour([pr, pg, pb]);
            }
        }
        let prop = Prop {
            origin,
            from: [x, y],
            row,
        };
        row += w;
        prop
    });
    Maps {
        props,
        isolated: Patch {
            at: [0, Y],
            size: [COLUMNS, row - Y],
            pixels,
        },
        background: backing.unwrap(),
    }
}
