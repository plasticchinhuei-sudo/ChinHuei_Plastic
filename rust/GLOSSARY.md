# Glossary (`MN_Door` Domain Terms -> Rust)

| Original Term | Meaning | Rust Equivalent |
| :--- | :--- | :--- |
| `w` (`width`) | Door leaf width in mm (X axis) | `DoorParams::width: f64` |
| `h` (`height`) | Door leaf height in mm (Z in 3D, Y in 2D) | `DoorParams::height: f64` |
| `t` (`thickness`) | Door leaf thickness in mm (Y in 3D) | `DoorParams::thickness: f64` |
| `kb` (`frameDepth`) | Composite frame depth/width in mm (`0` = no frame) | `DoorParams::frame_depth: f64` |
| `dk` (`frameWidth`) | Composite frame jamb thickness in mm (`0` = no frame) | `DoorParams::frame_width: f64` |
| `nc` (`casingWidth`) | L-casing width in mm (`0` = disabled) | `DoorParams::casing_width: f64` |
| `hc` (`rebateDepth`) | Door stop / rebate width in mm (`0` = disabled) | `DoorParams::rebate_depth: f64` |
| `kh` (`gap`) | Clearance gap between leaf and jamb in mm | `DoorParams::gap: f64` |
| `bulge` | **Signed sagitta in mm** (NOT DXF `tan(theta/4)`!) | `Shape::bulge: Option<f64>` |
| `center` / `inside` / `pocket` | CNC job types (Centerline, Inside Cut, Pocket) | `JobKind::{Center, Inside, Pocket}` |
| `MN_CanhCua` | Leaf solid layer/group name | `LEAF_LAYER_NAME` |
| `MN_KhungComposite` | Composite frame layer/group name | `FRAME_LAYER_NAME` |
| `MN_Edge_Banding_CanhKhoa` | Lock-edge banding marker layer | `LOCK_MARK_LAYER_NAME` |
| `KHOA` | Lock-edge tag / side (`x = 0` or `x = w`) | `LOCK_EDGE_NAME` |
| `Value = 0` | Numeric `0` explicitly disables a feature/depth/frame | Preserved without fallback override |
