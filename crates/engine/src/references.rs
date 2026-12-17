//! Deterministic reference discovery through OpenAlex, DBLP and arXiv.
//!
//! Search is explicit: the UI shows the exact request URL and only calls the provider after the
//! user presses Search. Only the query and source leave the machine; no project file is sent.

use serde::Serialize;
use serde_json::Value;

use crate::doi;

const MAX_QUERY: usize = 200;
const MAX_RESULTS: usize = 5;
const MAX_XML_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub source: String,
    pub id: String,
    pub key: String,
    pub title: String,
    pub authors: String,
    pub year: String,
    pub venue: String,
    pub doi: String,
    pub url: String,
    pub entry: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicate_of: Option<String>,
}

pub fn validate_source(source: &str) -> Result<&'static str, String> {
    match source.trim().to_ascii_lowercase().as_str() {
        "openalex" => Ok("openalex"),
        "dblp" => Ok("dblp"),
        "arxiv" => Ok("arxiv"),
        _ => Err("unknown reference source; choose OpenAlex, DBLP or arXiv".into()),
    }
}

pub fn validate_query(query: &str) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("enter a reference search query, DOI or arXiv ID".into());
    }
    if query.chars().count() > MAX_QUERY {
        return Err(format!("the reference query is longer than {MAX_QUERY} characters"));
    }
    if query.chars().any(char::is_control) {
        return Err("the reference query contains control characters".into());
    }
    Ok(query.to_string())
}

fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn encode_path(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn arxiv_id(query: &str) -> Option<String> {
    let mut query = query.trim();
    for prefix in ["https://arxiv.org/abs/", "http://arxiv.org/abs/", "https://arxiv.org/pdf/", "http://arxiv.org/pdf/", "arXiv:", "arxiv:"] {
        if let Some(rest) = query.strip_prefix(prefix) {
            query = rest.trim();
            break;
        }
    }
    let query = query.trim_end_matches(".pdf").trim();
    let (base, suffix) = match query.rsplit_once('v') {
        Some((base, version)) if !version.is_empty() && version.chars().all(|ch| ch.is_ascii_digit()) => (base, Some(version)),
        _ => (query, None),
    };
    let (first, second) = base.split_once('.')?;
    if first.len() == 4
        && first.chars().all(|ch| ch.is_ascii_digit())
        && (4..=5).contains(&second.len())
        && second.chars().all(|ch| ch.is_ascii_digit())
    {
        Some(match suffix {
            Some(version) => format!("{base}v{version}"),
            None => base.to_string(),
        })
    } else {
        None
    }
}

pub fn url(source: &str, query: &str) -> Result<String, String> {
    let source = validate_source(source)?;
    let query = validate_query(query)?;
    Ok(match source {
        "openalex" => match doi::normalize(&query) {
            Ok(doi) => format!("https://api.openalex.org/works/https://doi.org/{}", encode_path(&doi)),
            Err(_) => format!("https://api.openalex.org/works?search={}&per-page={MAX_RESULTS}", encode_component(&query)),
        },
        "dblp" => format!("https://dblp.org/search/publ/api?q={}&format=json&h={MAX_RESULTS}", encode_component(&query)),
        "arxiv" => match arxiv_id(&query) {
            Some(id) => format!("https://export.arxiv.org/api/query?id_list={}&max_results={MAX_RESULTS}", encode_component(&id)),
            None => format!("https://export.arxiv.org/api/query?search_query=all:{}&max_results={MAX_RESULTS}", encode_component(&query)),
        },
        _ => unreachable!(),
    })
}

/// Searches one provider and assigns unique citation keys plus duplicate DOI markers.
pub fn search(source: &str, query: &str, existing: &[String], duplicate_dois: &[(String, String)]) -> Result<(String, Vec<Item>), String> {
    let source = validate_source(source)?;
    let url = url(source, query)?;
    let bytes = match source {
        "openalex" => doi::curl_json(&url, "15", "OpenAlex")?,
        "dblp" => doi::curl_json(&url, "15", "DBLP")?,
        "arxiv" => doi::curl_json(&url, "20", "arXiv")?,
        _ => return Err("unknown reference source".into()),
    };
    let mut keys = doi::ImportKeys::new(existing);
    let items = match source {
        "openalex" => parse_openalex(&bytes, &mut keys, duplicate_dois)?,
        "dblp" => parse_dblp(&bytes, &mut keys, duplicate_dois)?,
        "arxiv" => parse_arxiv(&bytes, &mut keys, duplicate_dois)?,
        _ => unreachable!(),
    };
    Ok((url, items))
}

fn family_of(authors: &str) -> String {
    let first = authors.split(" and ").next().unwrap_or("").trim();
    let family = match first.split_once(',') {
        Some((family, _)) => family.trim(),
        None => first.split_whitespace().last().unwrap_or(first),
    };
    if family.is_empty() { "anon".to_string() } else { family.to_string() }
}

struct Found<'a> {
    source: &'a str,
    id: &'a str,
    kind: &'a str,
    authors: Option<String>,
    title: &'a str,
    year: &'a str,
    venue: &'a str,
    doi: &'a str,
    url: &'a str,
}

fn make_item(found: Found<'_>, keys: &mut doi::ImportKeys, duplicate_dois: &[(String, String)]) -> Item {
    let family = family_of(found.authors.as_deref().unwrap_or("anon"));
    let base = format!("{}{}{}", doi::key_part(&family), found.year, doi::key_part(found.title));
    let fields = [
        ("author", found.authors.clone()),
        ("title", Some(found.title.to_string())),
        ("journal", (found.kind == "article" && !found.venue.is_empty()).then(|| found.venue.to_string())),
        ("booktitle", (found.kind != "article" && !found.venue.is_empty()).then(|| found.venue.to_string())),
        ("year", Some(found.year.to_string())),
    ];
    let entry = keys.assign(doi::make_entry(found.kind, &base, found.title, &fields, found.doi, found.url));
    let duplicate_of = pho_typeset_bib::normalize_doi(&entry.doi)
        .and_then(|normalized| duplicate_dois.iter().find(|(known, _)| *known == normalized).map(|(_, key)| key.clone()));
    Item {
        source: found.source.to_string(),
        id: found.id.to_string(),
        key: entry.key.clone(),
        title: entry.title.clone(),
        authors: found.authors.unwrap_or_default(),
        year: found.year.to_string(),
        venue: found.venue.to_string(),
        doi: entry.doi.clone(),
        url: entry.url.clone(),
        entry: entry.entry,
        duplicate_of,
    }
}

fn parse_openalex(bytes: &[u8], keys: &mut doi::ImportKeys, duplicate_dois: &[(String, String)]) -> Result<Vec<Item>, String> {
    let value = doi::parse_bounded_json(bytes, "OpenAlex")?;
    let works: Vec<&Value> = if let Some(results) = value.get("results").and_then(Value::as_array) {
        results.iter().take(MAX_RESULTS).collect()
    } else if value.get("id").is_some() || value.get("display_name").is_some() {
        vec![&value]
    } else {
        Vec::new()
    };
    let mut items = Vec::new();
    for work in works {
        let Some(title) =
            work.get("display_name").or_else(|| work.get("title")).and_then(Value::as_str).map(str::trim).filter(|title| !title.is_empty())
        else {
            continue;
        };
        let authors: Vec<String> = work
            .get("authorships")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|authorship| Some(authorship.get("author")?.get("display_name")?.as_str()?.to_string()))
            .filter(|name| !name.trim().is_empty())
            .collect();
        let authors = (!authors.is_empty()).then(|| authors.join(" and "));
        let year = work.get("publication_year").and_then(Value::as_u64).map(|year| year.to_string()).unwrap_or_else(|| "nd".into());
        let venue = work.pointer("/primary_location/source/display_name").and_then(Value::as_str).unwrap_or("");
        let doi_raw = work.get("doi").and_then(Value::as_str).unwrap_or("");
        let doi = doi::normalize(doi_raw).unwrap_or_default();
        let url = if doi_raw.is_empty() { work.get("id").and_then(Value::as_str).unwrap_or("") } else { doi_raw };
        let id = work.get("id").and_then(Value::as_str).unwrap_or("");
        let kind = match work.get("type").and_then(Value::as_str) {
            Some("proceedings-article" | "proceedings") => "inproceedings",
            Some("book-chapter") => "incollection",
            Some("book" | "monograph") => "book",
            Some("dissertation") => "phdthesis",
            Some("report") => "techreport",
            _ => "article",
        };
        items.push(make_item(Found { source: "openalex", id, kind, authors, title, year: &year, venue, doi: &doi, url }, keys, duplicate_dois));
    }
    Ok(items)
}

fn xml_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find(&close)?;
    let text = decode_entities(&rest[..end]);
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

fn parse_arxiv(bytes: &[u8], keys: &mut doi::ImportKeys, duplicate_dois: &[(String, String)]) -> Result<Vec<Item>, String> {
    if bytes.len() > MAX_XML_BYTES {
        return Err("arXiv response exceeds the 4 MiB size limit".into());
    }
    let body = String::from_utf8_lossy(bytes);
    let mut items = Vec::new();
    let mut rest = body.as_ref();
    while items.len() < MAX_RESULTS {
        let Some(start) = rest.find("<entry>") else { break };
        let after = &rest[start + "<entry>".len()..];
        let Some(end) = after.find("</entry>") else { break };
        let block = &after[..end];
        rest = &after[end + "</entry>".len()..];
        let Some(title) = xml_text(block, "title") else { continue };
        let id_url = xml_text(block, "id").unwrap_or_default();
        if id_url.is_empty() {
            continue;
        }
        let id =
            id_url.strip_prefix("http://arxiv.org/abs/").or_else(|| id_url.strip_prefix("https://arxiv.org/abs/")).unwrap_or(&id_url).to_string();
        let mut authors = Vec::new();
        let mut lookup = block;
        while let Some(pos) = lookup.find("<author>") {
            let author_block = &lookup[pos + "<author>".len()..];
            let Some(end) = author_block.find("</author>") else { break };
            if let Some(name) = xml_text(&author_block[..end], "name") {
                authors.push(name);
            }
            lookup = &author_block[end + "</author>".len()..];
        }
        let authors = (!authors.is_empty()).then(|| authors.join(" and "));
        let year = xml_text(block, "published")
            .and_then(|date| date.split('-').next().filter(|year| year.len() == 4).map(str::to_string))
            .unwrap_or_else(|| "nd".into());
        let venue = xml_text(block, "arxiv:journal_ref").unwrap_or_else(|| "arXiv".into());
        let doi_raw = xml_text(block, "arxiv:doi").unwrap_or_default();
        let doi = doi::normalize(&doi_raw).unwrap_or_default();
        let mut item = make_item(
            Found { source: "arxiv", id: &id, kind: "article", authors, title: &title, year: &year, venue: &venue, doi: &doi, url: &id_url },
            keys,
            duplicate_dois,
        );
        if !id.is_empty() {
            item.entry = item.entry.replacen("}\n", &format!("  eprint = {{{id}}},\n}}\n"), 1);
        }
        items.push(item);
    }
    Ok(items)
}

fn dblp_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        Value::Object(map) => map.get("text").and_then(Value::as_str).map(|text| text.trim().to_string()).filter(|text| !text.is_empty()),
        _ => None,
    }
}

fn dblp_authors(value: Option<&Value>) -> Option<String> {
    let authors = match value? {
        Value::Array(list) => list.iter().filter_map(dblp_text).collect::<Vec<_>>(),
        other => dblp_text(other).into_iter().collect(),
    };
    (!authors.is_empty()).then(|| authors.join(" and "))
}

fn parse_dblp(bytes: &[u8], keys: &mut doi::ImportKeys, duplicate_dois: &[(String, String)]) -> Result<Vec<Item>, String> {
    let value = doi::parse_bounded_json(bytes, "DBLP")?;
    let hits: Vec<&Value> = match value.pointer("/result/hits/hit") {
        Some(Value::Array(list)) => list.iter().take(MAX_RESULTS).collect(),
        Some(hit @ Value::Object(_)) => vec![hit],
        _ => Vec::new(),
    };
    let mut items = Vec::new();
    for hit in hits {
        let Some(info) = hit.get("info") else { continue };
        let Some(title) = info.get("title").and_then(Value::as_str).map(str::trim).filter(|title| !title.is_empty()) else { continue };
        let authors = dblp_authors(info.get("authors").and_then(|authors| authors.get("author")));
        let year = info
            .get("year")
            .and_then(|year| year.as_str().map(str::to_string).or_else(|| year.as_u64().map(|year| year.to_string())))
            .unwrap_or_else(|| "nd".into());
        let venue = info.get("venue").and_then(Value::as_str).unwrap_or("");
        let doi = info.get("doi").and_then(Value::as_str).and_then(|doi| doi::normalize(doi).ok()).unwrap_or_default();
        let url = info.get("ee").and_then(Value::as_str).or_else(|| info.get("url").and_then(Value::as_str)).unwrap_or("");
        let id = hit.get("@id").and_then(Value::as_str).or_else(|| info.get("key").and_then(Value::as_str)).unwrap_or("");
        let kind = match info.get("type").and_then(Value::as_str).unwrap_or_default() {
            kind if kind.contains("Journal") => "article",
            kind if kind.contains("Conference") => "inproceedings",
            kind if kind.contains("Book") || kind.contains("Thesis") => "book",
            _ => "misc",
        };
        items.push(make_item(Found { source: "dblp", id, kind, authors, title, year: &year, venue, doi: &doi, url }, keys, duplicate_dois));
    }
    Ok(items)
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        if let Some(end) = after.find(';') {
            let entity = &after[1..end];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32),
                _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_encode_queries_and_route_doi_and_arxiv_ids() {
        assert_eq!(url("openalex", "graph neural networks").unwrap(), "https://api.openalex.org/works?search=graph%20neural%20networks&per-page=5");
        assert_eq!(url("openalex", "10.1000/xyz").unwrap(), "https://api.openalex.org/works/https://doi.org/10.1000/xyz");
        assert_eq!(url("dblp", "a & b").unwrap(), "https://dblp.org/search/publ/api?q=a%20%26%20b&format=json&h=5");
        assert_eq!(url("arxiv", "2401.12345").unwrap(), "https://export.arxiv.org/api/query?id_list=2401.12345&max_results=5");
        assert_eq!(url("arxiv", "arXiv:2401.12345v2").unwrap(), "https://export.arxiv.org/api/query?id_list=2401.12345v2&max_results=5");
        assert!(url("arxiv", "   ").is_err());
        assert!(url("unknown", "x").is_err());
        assert!(url("dblp", &"x".repeat(201)).is_err());
        assert!(url("dblp", "a\nb").is_err());
    }

    #[test]
    fn parses_openalex_results_with_authors_doi_and_duplicate_marker() {
        let body = serde_json::json!({
            "results": [{
                "id": "https://openalex.org/W1",
                "doi": "https://doi.org/10.1000/ABC",
                "display_name": "A Study of Things",
                "publication_year": 2024,
                "authorships": [{"author": {"display_name": "Ada Lovelace"}}, {"author": {"display_name": "Grace Hopper"}}],
                "primary_location": {"source": {"display_name": "Journal of Tests"}},
                "type": "article"
            }]
        });
        let bytes = serde_json::to_vec(&body).unwrap();
        let mut keys = doi::ImportKeys::new(&[]);
        let items = parse_openalex(&bytes, &mut keys, &[("10.1000/abc".into(), "existing".into())]).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].key, "lovelace2024astudyofthings");
        assert_eq!(items[0].authors, "Ada Lovelace and Grace Hopper");
        assert_eq!(items[0].venue, "Journal of Tests");
        assert_eq!(items[0].duplicate_of.as_deref(), Some("existing"));
        assert!(items[0].entry.contains("author = {Ada Lovelace and Grace Hopper}"));
        assert!(items[0].entry.contains("doi = {10.1000/ABC}"));
        let duplicate_keys = parse_openalex(&bytes, &mut keys, &[]).unwrap();
        assert_eq!(duplicate_keys[0].key, "lovelace2024astudyofthingsa");
    }

    #[test]
    fn parses_dblp_hits_objects_and_unique_keys() {
        let body = serde_json::json!({
            "result": {"hits": {"hit": [
                {"@id": "https://dblp.org/rec/conf/x/1", "info": {
                    "title": "A Conference Paper",
                    "authors": {"author": [{"text": "Ada Lovelace"}, {"text": "Grace Hopper"}]},
                    "year": "2023",
                    "venue": "Proceedings of X",
                    "type": "Conference and Workshop Papers",
                    "ee": "https://example.com/paper",
                    "doi": "10.1000/conf"
                }},
                {"@id": "https://dblp.org/rec/conf/x/1", "info": {
                    "title": "A Conference Paper",
                    "authors": {"author": {"text": "Ada Lovelace"}},
                    "year": 2023,
                    "type": "Conference and Workshop Papers"
                }}
            ]}}
        });
        let bytes = serde_json::to_vec(&body).unwrap();
        let mut keys = doi::ImportKeys::new(&[]);
        let items = parse_dblp(&bytes, &mut keys, &[]).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].key, "lovelace2023aconferencepaper");
        assert_eq!(items[0].authors, "Ada Lovelace and Grace Hopper");
        assert!(items[0].entry.contains("@inproceedings{lovelace2023aconferencepaper,"));
        assert_eq!(items[1].key, "lovelace2023aconferencepapera");
    }

    #[test]
    fn parses_arxiv_atom_entries_and_decodes_entities() {
        let xml = r#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<entry>
  <id>http://arxiv.org/abs/2401.12345v1</id>
  <title>A &amp; B Study
  of Things</title>
  <published>2024-01-20T00:00:00Z</published>
  <author><name>Ada Lovelace</name></author>
  <author><name>Grace Hopper</name></author>
  <arxiv:doi>10.1000/arxiv</arxiv:doi>
  <arxiv:journal_ref>Journal of Tests</arxiv:journal_ref>
</entry>
</feed>"#;
        let mut keys = doi::ImportKeys::new(&[]);
        let items = parse_arxiv(xml.as_bytes(), &mut keys, &[]).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "2401.12345v1");
        assert_eq!(items[0].title, "A & B Study of Things");
        assert_eq!(items[0].authors, "Ada Lovelace and Grace Hopper");
        assert_eq!(items[0].year, "2024");
        assert_eq!(items[0].venue, "Journal of Tests");
        assert_eq!(items[0].key, "lovelace2024abstudyofthings");
        assert!(items[0].entry.contains("eprint = {2401.12345v1}"));
    }
}
