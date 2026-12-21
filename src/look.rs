use iced::{Color, Theme, widget::button};
use serde::{Deserialize, Serialize};
pub const STYLES: [(&str, [&str; 3]); 25] = [
    ("Pulso", ["#101014", "#F7F4FA", "#FF4165"]),
    ("Aurora", ["#08171C", "#E1FBF9", "#44E0C7"]),
    ("Índigo", ["#121327", "#F7F5FF", "#A19AFF"]),
    ("Atardecer", ["#231426", "#FFEDF1", "#FF9072"]),
    ("Porcelana", ["#F0F4F8", "#172942", "#006C83"]),
    ("Neón", ["#10101D", "#F3F6FF", "#51CFFF"]),
    ("Lima", ["#121811", "#EFFBEF", "#B0EF51"]),
    ("Arena", ["#FFF4E3", "#342620", "#A03415"]),
    ("Vino", ["#211019", "#FCEAF2", "#F677AA"]),
    ("Océano", ["#091729", "#DCEAFF", "#549CFF"]),
    ("Orquídea", ["#21122F", "#FBEEFF", "#DA83FF"]),
    ("Bosque", ["#0D201B", "#F1FFF9", "#60DB88"]),
    ("Nieve", ["#FAFAFA", "#161622", "#8A267F"]),
    ("Miel", ["#1D1710", "#FDEDD8", "#FFA833"]),
    ("Tinta", ["#070708", "#F8F8F8", "#DDDDDD"]),
    ("Coral", ["#201516", "#FFEFE8", "#FF7567"]),
    ("Lavanda", ["#F4F1FF", "#23203E", "#6740CD"]),
    ("Menta", ["#E7FCF6", "#162F2B", "#00785C"]),
    ("Acero", ["#17212C", "#F2F7FA", "#99BBDD"]),
    ("Laguna", ["#10161F", "#EBF2FC", "#50E1C0"]),
    ("Iris", ["#19172A", "#F4EFFF", "#B8A0FF"]),
    ("Cobre", ["#211B19", "#FFF3E6", "#FFAD70"]),
    ("Ártico", ["#F2F6FC", "#152441", "#1759CA"]),
    ("Rubí", ["#190F19", "#FFF0F5", "#FB6294"]),
    ("Grafito", ["#111214", "#F2F3F5", "#F3CE60"]),
];
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Look {
    pub colors: [String; 3],
    pub es: bool,
    #[serde(default)]
    pub manual: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            colors: STYLES[0].1.map(String::from),
            es: std::env::var("LANG").unwrap_or_default().starts_with("es"),
            manual: false,
        }
    }
}
pub fn hex(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let x = u32::from_str_radix(h, 16).ok()?;
    Some(Color::from_rgb8((x >> 16) as u8, (x >> 8) as u8, x as u8))
}
fn contrast(a: Color, b: Color) -> f32 {
    let lum = |c: Color| {
        let [r, g, b, _] = c.into_linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let ratio = lum(a) / lum(b);
    ratio.max(1. / ratio)
}
impl Look {
    pub fn theme(&self) -> Option<Theme> {
        let [Some(background), Some(text), Some(primary)] = self.colors.each_ref().map(|c| hex(c))
        else {
            return None;
        };
        if contrast(background, text) < 4.5 || contrast(background, primary) < 3.0 {
            return None;
        }
        Some(Theme::custom(
            "Timbryx",
            iced::theme::Palette {
                background,
                text,
                primary,
                ..Theme::TokyoNight.palette()
            },
        ))
    }
    pub fn load() -> Self {
        std::fs::read(super::path().with_file_name("appearance-v1.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<Self>(&v).ok())
            .filter(|l| l.theme().is_some())
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = super::path().with_file_name("appearance-v1.json");
        std::fs::create_dir_all(p.parent().unwrap())?;
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, p)
    }
}
pub fn soft(t: &Theme, s: button::Status) -> button::Style {
    let mut style = button::secondary(t, s);
    style.border.radius = 9.into();
    if s == button::Status::Active {
        style.background = Some(t.extended_palette().background.weak.color.into());
        style.text_color = t.palette().text;
    }
    style
}
pub fn action(t: &Theme, s: button::Status) -> button::Style {
    let mut style = button::primary(t, s);
    style.border.radius = 9.into();
    style
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets() {
        for (_, colors) in STYLES {
            let look = Look {
                colors: colors.map(String::from),
                es: true,
                manual: false,
            };
            assert!(look.theme().is_some());
            assert_eq!(
                look,
                serde_json::from_str(&serde_json::to_string(&look).unwrap()).unwrap()
            )
        }
    }
    #[test]
    fn invalid() {
        let mut look = Look::default();
        look.colors[1] = look.colors[0].clone();
        assert!(look.theme().is_none());
        assert!(hex("#ééé").is_none());
        assert!(hex("#12").is_none())
    }
}
