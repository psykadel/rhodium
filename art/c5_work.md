# C5 · camera study

Use the [Yamaha C5 specifications](https://jp.yamaha.com/products/musical_instruments/pianos/grand_pianos/c5m/specs.html) for nominal closed-case dimensions, keyboard, finish and pedals. Follow the stance of [this photographed piano](https://www.coachhousepianos.co.uk/product/yamaha-c5-grand-piano-c1989/). Build the raised wing, support, desk, curved rim, keybed and fallboard, decal, full set of playing levers, plate, strings, visible dampers and tuning hardware, three tapered legs with castors and the pedal lyre. Match the Rhodes studio with a black world, generous edge lighting and two camera positions. Use the native scene for detail inspection and export moving geometry, lighting maps and contact poses for real-time play. Verify an unbroken rim, supports, three floor contacts, individual key travel, both ends of the keyboard and a stable camera path through a musical phrase.

## Outcome

The first two passes adjusted the rim profile, camera angle and glare. Reflection cards and narrower key lighting kept the raised wing legible against black. The final pass joined bevel seams on eight small areas while preserving the authored camera and key positions. Blender Agent Studio inspected the final file and rendered both cameras at rest and with a chord. See the [report](final_report.md) for verification and reproduction steps.

## Fallboard lettering

A [1991 C5](https://www.brighamlarsonpianos.com/products/1991-yamaha-c5-5041055) provides a [straight-on view](https://www.brighamlarsonpianos.com/cdn/shop/files/IMG_2756_1.jpg?v=1725553953&width=1946) of the brass YAMAHA inlay. The photographed word spans roughly 665 pixels at a cap height of 100 pixels. The first letter forks deeper and is narrower than the M. The H–A interval is wider than the gap between the preceding A and H. Comparing a uniform layout against the measured centres favoured the individual positions.

The new outlines and spacing are editable in [c5.py](c5.py). The inlay is about 137.8 mm wide and 20.8 mm tall based on the white keys in the photograph. Exact physical dimensions are estimated. The six beveled brass pieces sit 0.28 mm above the black lacquer. No external typeface, photo texture or downloaded logo is used in the model. YAMAHA identifies the reference piano. The two live projections were rendered again. The six new inlay meshes leave the key and pedal geometry and camera matrices unchanged.
