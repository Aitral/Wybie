use crate::models::garment::GarmentCategory;

/// Metadatos OpenGraph/HTML extraídos de una página de producto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtractedPageMeta {
    pub title: Option<String>,
    pub image_url: Option<String>,
    pub price: Option<String>,
    pub site_name: Option<String>,
}

/// Extrae metadatos OpenGraph, Twitter Card y `<title>` desde HTML crudo.
pub fn extract_page_meta(html: &str, page_url: &str) -> ExtractedPageMeta {
    let lower = html.to_ascii_lowercase();
    let mut og_t: Option<String> = None;
    let mut tw_t: Option<String> = None;
    let mut og_i: Option<String> = None;
    let mut tw_i: Option<String> = None;
    let mut site: Option<String> = None;
    let mut amt: Option<String> = None;
    let mut cur: Option<String> = None;
    for (key, val) in scan_meta_tags(html, &lower) {
        match key.as_str() {
            "og:title" if og_t.is_none() => og_t = Some(val),
            "twitter:title" if tw_t.is_none() => tw_t = Some(val),
            "og:image" if og_i.is_none() => og_i = Some(val),
            "twitter:image" if tw_i.is_none() => tw_i = Some(val),
            "og:site_name" if site.is_none() => site = Some(val),
            "product:price:amount" if amt.is_none() => amt = Some(val),
            "product:price:currency" if cur.is_none() => cur = Some(val),
            _ => {}
        }
    }
    let title = og_t.or(tw_t).or_else(|| extract_html_title(html, &lower));
    let image_url = og_i.or(tw_i).map(|u| resolve_relative_url(&u, page_url));
    let price = amt.map(|a| match cur { Some(c) => format!("{a} {c}"), None => a });
    ExtractedPageMeta { title, image_url, price, site_name: site }
}

/// Infiere una categoría de prenda a partir de palabras clave en español o inglés.
pub fn infer_category_hint(text: &str) -> Option<GarmentCategory> {
    const KEYWORDS: &[(&[&str], GarmentCategory)] = &[
        (&["vestido", "dress"], GarmentCategory::Dress),
        (&["chamarra", "chaqueta", "abrigo", "blazer", "gabardina", "jacket", "coat"], GarmentCategory::Outerwear),
        (&["pantalón", "pantalon", "jeans", "falda", "short"], GarmentCategory::Bottom),
        (&["zapato", "botín", "botin", "bota", "tenis", "mocasín", "mocasin", "loafer", "sneaker", "boot"], GarmentCategory::Shoes),
        (&["bolso", "bolsa", "cinturón", "cinturon", "bufanda", "gorra", "bag"], GarmentCategory::Accessory),
        (&["camisa", "camiseta", "blusa", "top", "suéter", "sueter", "sweater"], GarmentCategory::Top),
    ];
    let lower = text.to_lowercase();
    KEYWORDS.iter().find(|(kws, _)| kws.iter().any(|k| lower.contains(k))).map(|(_, c)| c.clone())
}

/// Extrae el dominio principal de una URL eliminando esquema, puerto y prefijo `www.`.
pub fn extract_host_label(url: &str) -> String {
    let trimmed = url.trim();
    let rest = trimmed.split_once("://").map_or(trimmed, |(_, r)| r);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth.rsplit_once('@').map_or(auth, |(_, h)| h).split(':').next().unwrap_or("").to_ascii_lowercase();
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

fn scan_meta_tags(html: &str, lower: &str) -> Vec<(String, String)> {
    let (mut results, mut pos) = (Vec::new(), 0);
    while let Some(rel) = lower[pos..].find("<meta") {
        let start = pos + rel + 5;
        let Some(end) = find_tag_end(html, start) else { break };
        if html.as_bytes().get(start).is_some_and(u8::is_ascii_whitespace) {
            results.extend(parse_meta_tag(&html[start..end]));
        }
        pos = end + 1;
    }
    results
}

fn find_tag_end(html: &str, from: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    html.as_bytes().get(from..)?.iter().enumerate().find_map(|(off, &b)| match (quote, b) {
        (Some(q), c) if c == q => { quote = None; None }
        (None, b'"' | b'\'') => { quote = Some(b); None }
        (None, b'>') => Some(from + off),
        _ => None,
    })
}

fn parse_meta_tag(tag: &str) -> Option<(String, String)> {
    let (mut key, mut content, bytes, mut i) = (None, None, tag.as_bytes(), 0);
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() { i += 1; }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() { i += 1; }
        let attr = tag[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() { i += 1; }
        if i >= bytes.len() || bytes[i] != b'=' { continue; }
        let (val, next_i) = read_attr_value(tag, i + 1);
        i = next_i;
        let trimmed = val.trim();
        if (attr == "property" || attr == "name") && !trimmed.is_empty() { key = Some(trimmed.to_ascii_lowercase()); }
        else if attr == "content" && !trimmed.is_empty() { content = Some(decode_html_entities(trimmed)); }
    }
    Some((key?, content?))
}

fn read_attr_value(tag: &str, mut i: usize) -> (String, usize) {
    let b = tag.as_bytes();
    while i < b.len() && b[i].is_ascii_whitespace() { i += 1; }
    if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
        let (q, start) = (b[i], i + 1);
        i = start;
        while i < b.len() && b[i] != q { i += 1; }
        return (tag[start..i].to_string(), (i + 1).min(b.len()));
    }
    let start = i;
    while i < b.len() && !b[i].is_ascii_whitespace() && !(b[i] == b'/' && i + 1 == b.len()) { i += 1; }
    (tag[start..i].to_string(), i)
}

fn extract_html_title(html: &str, lower: &str) -> Option<String> {
    let content_start = find_tag_end(html, lower.find("<title")? + 6)? + 1;
    let close_rel = lower[content_start..].find("</title>")?;
    let text = html[content_start..content_start + close_rel].trim();
    (!text.is_empty()).then(|| decode_html_entities(text))
}

fn resolve_relative_url(raw: &str, page_url: &str) -> String {
    if !raw.starts_with('/') || raw.starts_with("//") { return raw.to_string(); }
    let Some((scheme, rest)) = page_url.trim().split_once("://") else { return raw.to_string(); };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() { raw.to_string() } else { format!("{scheme}://{authority}{raw}") }
}

fn decode_html_entities(raw: &str) -> String {
    raw.replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_complete_opengraph_and_resolves_relative_image() {
        let html = r#"
        <html><head>
            <meta property="og:title" content="Blazer Lino Arena">
            <meta property="og:image" content="/assets/blazer.jpg">
            <meta property="og:site_name" content="Tienda Norte">
            <meta property="product:price:amount" content="1299.00">
            <meta property="product:price:currency" content="MXN">
        </head></html>"#;

        let meta = extract_page_meta(html, "https://www.tiendanorte.mx/productos/blazer");
        assert_eq!(meta.title.as_deref(), Some("Blazer Lino Arena"));
        assert_eq!(meta.image_url.as_deref(), Some("https://www.tiendanorte.mx/assets/blazer.jpg"));
        assert_eq!(meta.site_name.as_deref(), Some("Tienda Norte"));
        assert_eq!(meta.price.as_deref(), Some("1299.00 MXN"));
    }

    #[test]
    fn tolerates_inverted_attribute_order_and_single_quotes() {
        let html = r#"
        <meta content='Tenis Piel Blanco' name='twitter:title' />
        <meta content='https://cdn.ejemplo.com/tenis.png' name='twitter:image' />
        "#;

        let meta = extract_page_meta(html, "https://ejemplo.com/tenis");
        assert_eq!(meta.title.as_deref(), Some("Tenis Piel Blanco"));
        assert_eq!(meta.image_url.as_deref(), Some("https://cdn.ejemplo.com/tenis.png"));
    }

    #[test]
    fn falls_back_to_title_tag_and_decodes_entities() {
        let html = r#"
        <html><head>
            <title>Camisa &amp; Blusa &quot;Verano&quot; &#39;26 &lt;Edición&gt;</title>
        </head></html>"#;

        let meta = extract_page_meta(html, "https://ejemplo.com");
        assert_eq!(meta.title.as_deref(), Some("Camisa & Blusa \"Verano\" '26 <Edición>"));
    }

    #[test]
    fn infers_garment_categories_and_host_labels() {
        assert_eq!(infer_category_hint("Suéter tejido marfil"), Some(GarmentCategory::Top));
        assert_eq!(infer_category_hint("Pantalón recto denim"), Some(GarmentCategory::Bottom));
        assert_eq!(infer_category_hint("Gabardina clásica beige"), Some(GarmentCategory::Outerwear));
        assert_eq!(infer_category_hint("Mocasín de piel"), Some(GarmentCategory::Shoes));
        assert_eq!(infer_category_hint("Vestido midi lino"), Some(GarmentCategory::Dress));
        assert_eq!(infer_category_hint("Bolso cruzado negro"), Some(GarmentCategory::Accessory));
        assert_eq!(infer_category_hint("Artículo sin categoría"), None);

        assert_eq!(extract_host_label("https://www.zara.com/mx/prenda"), "zara.com");
        assert_eq!(extract_host_label("http://shop.mango.com:8080/es"), "shop.mango.com");
        assert_eq!(extract_host_label("HTTPS://WWW.BERSHKA.COM/mx"), "bershka.com");
    }
}
