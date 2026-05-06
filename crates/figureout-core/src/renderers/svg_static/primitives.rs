pub fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn fmt(value: f64) -> String {
    if value.abs() < 0.0005 {
        "0".to_string()
    } else {
        format!("{value:.2}")
    }
}

pub fn text(x: f64, y: f64, class_name: &str, anchor: &str, value: &str) -> String {
    format!(
        r#"<text class="{class_name}" x="{}" y="{}" text-anchor="{anchor}">{}</text>"#,
        fmt(x),
        fmt(y),
        escape_xml(value)
    )
}

pub fn line(x1: f64, y1: f64, x2: f64, y2: f64, class_name: &str) -> String {
    line_with_attrs(x1, y1, x2, y2, class_name, &[])
}

pub fn line_with_attrs(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    class_name: &str,
    attrs: &[(&str, String)],
) -> String {
    format!(
        r#"<line class="{class_name}"{} x1="{}" y1="{}" x2="{}" y2="{}"/>"#,
        attrs_to_string(attrs),
        fmt(x1),
        fmt(y1),
        fmt(x2),
        fmt(y2)
    )
}

pub fn circle(cx: f64, cy: f64, r: f64, class_name: &str) -> String {
    circle_with_attrs(cx, cy, r, class_name, &[])
}

pub fn circle_with_attrs(
    cx: f64,
    cy: f64,
    r: f64,
    class_name: &str,
    attrs: &[(&str, String)],
) -> String {
    format!(
        r#"<circle class="{class_name}"{} cx="{}" cy="{}" r="{}"/>"#,
        attrs_to_string(attrs),
        fmt(cx),
        fmt(cy),
        fmt(r)
    )
}

pub fn rect_with_attrs(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    class_name: &str,
    attrs: &[(&str, String)],
) -> String {
    format!(
        r#"<rect class="{class_name}"{} x="{}" y="{}" width="{}" height="{}"/>"#,
        attrs_to_string(attrs),
        fmt(x),
        fmt(y),
        fmt(width),
        fmt(height)
    )
}

pub fn path(d: &str, class_name: &str) -> String {
    format!(r#"<path class="{class_name}" d="{}"/>"#, escape_xml(d))
}

fn attrs_to_string(attrs: &[(&str, String)]) -> String {
    if attrs.is_empty() {
        return String::new();
    }

    attrs
        .iter()
        .map(|(key, value)| format!(r#" {key}="{}""#, escape_xml(value)))
        .collect::<Vec<_>>()
        .join("")
}
