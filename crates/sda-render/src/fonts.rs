//! Bundled fonts. Roboto Slab is Apache 2.0. Every other family is OFL.
//! The license texts live next to the ttf files. Literata, Jost and Nunito
//! Sans ship a SemiBold as their heavy face, which a bold request picks.

/// Family name and font bytes for every bundled face.
pub fn fonts() -> &'static [(&'static str, &'static [u8])] {
    &[
        ("Inter", include_bytes!("../fonts/Inter-Regular.ttf")),
        ("Inter", include_bytes!("../fonts/Inter-Bold.ttf")),
        (
            "Noto Serif",
            include_bytes!("../fonts/NotoSerif-Regular.ttf"),
        ),
        ("Noto Serif", include_bytes!("../fonts/NotoSerif-Bold.ttf")),
        ("Lora", include_bytes!("../fonts/Lora-Regular.ttf")),
        ("Lora", include_bytes!("../fonts/Lora-Bold.ttf")),
        (
            "Roboto Slab",
            include_bytes!("../fonts/RobotoSlab-Regular.ttf"),
        ),
        (
            "Roboto Slab",
            include_bytes!("../fonts/RobotoSlab-Bold.ttf"),
        ),
        (
            "Playfair Display",
            include_bytes!("../fonts/PlayfairDisplay-Regular.ttf"),
        ),
        (
            "Playfair Display",
            include_bytes!("../fonts/PlayfairDisplay-Bold.ttf"),
        ),
        ("Literata", include_bytes!("../fonts/Literata-Regular.ttf")),
        ("Literata", include_bytes!("../fonts/Literata-SemiBold.ttf")),
        ("Jost*", include_bytes!("../fonts/Jost-Regular.ttf")),
        ("Jost*", include_bytes!("../fonts/Jost-SemiBold.ttf")),
        (
            "Nunito Sans",
            include_bytes!("../fonts/NunitoSans-Regular.ttf"),
        ),
        (
            "Nunito Sans",
            include_bytes!("../fonts/NunitoSans-SemiBold.ttf"),
        ),
        ("Cinzel", include_bytes!("../fonts/Cinzel-Regular.ttf")),
        ("Cinzel", include_bytes!("../fonts/Cinzel-Bold.ttf")),
    ]
}
