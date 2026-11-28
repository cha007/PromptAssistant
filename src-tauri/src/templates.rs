use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub hotkey: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateInfo {
    pub id: String,
    pub title: String,
    pub category: String,
    pub tags: Vec<String>,
    pub description: String,
    pub updated: String,
    pub hotkey: String,
    pub body: String,
    pub mtime: u64,
}

pub fn templates_dir() -> PathBuf {
    let local = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("templates")));
    if let Some(ref p) = local {
        if p.is_dir() {
            return p.clone();
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("templates"));
    if let Some(ref p) = manifest {
        if p.is_dir() {
            return p.clone();
        }
    }
    local.unwrap_or_else(|| PathBuf::from("templates"))
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].replace("\\\"", "\"").replace("\\n", "\n")
    } else {
        s.to_string()
    }
}

fn parse_inline_array(s: &str) -> Vec<String> {
    if s.len() < 2 {
        return Vec::new();
    }
    s[1..s.len() - 1]
        .split(',')
        .map(unquote)
        .filter(|x| !x.is_empty())
        .collect()
}

fn set_value(meta: &mut Meta, key: &str, value: &str) {
    match key {
        "title" => meta.title = unquote(value),
        "category" => meta.category = unquote(value),
        "description" => meta.description = unquote(value),
        "updated" => meta.updated = unquote(value),
        "hotkey" => meta.hotkey = unquote(value),
        _ => {}
    }
}

fn set_vec(meta: &mut Meta, key: &str, values: Vec<String>) {
    if key == "tags" {
        meta.tags = values;
    }
}

fn push_vec(meta: &mut Meta, key: &str, value: String) {
    if key == "tags" {
        meta.tags.push(value);
    }
}

fn parse(text: &str) -> (Meta, String) {
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    let normalized = source.replace("\r\n", "\n");
    let mut meta = Meta::default();

    if let Some(after) = normalized.strip_prefix("---\n") {
        let parsed = if let Some(end) = after.find("\n---\n") {
            Some((&after[..end], after[end + 6..].trim().to_string()))
        } else if let Some(end) = after.find("\n---") {
            Some((&after[..end], after[end + 4..].trim().to_string()))
        } else {
            None
        };

        if let Some((block, body)) = parsed {
            let mut array_key: Option<String> = None;
            for line in block.lines() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                    if let Some(key) = &array_key {
                        push_vec(&mut meta, key, unquote(item));
                    }
                    continue;
                }
                if let Some((key, value)) = line.split_once(':') {
                    let key = key.trim().to_string();
                    let value = value.trim();
                    if value.is_empty() {
                        set_vec(&mut meta, &key, Vec::new());
                        array_key = Some(key);
                    } else if value.starts_with('[') && value.ends_with(']') {
                        set_vec(&mut meta, &key, parse_inline_array(value));
                        array_key = None;
                    } else {
                        set_value(&mut meta, &key, value);
                        array_key = None;
                    }
                }
            }
            return (meta, body);
        }
    }

    (meta, source.trim().to_string())
}

fn fmt(value: &str) -> String {
    let needs_quote = value.is_empty()
        || value.trim() != value
        || value
            .chars()
            .any(|c| matches!(c, ':' | '#' | '[' | ']' | '{' | '}' | '"' | ',' | '\n' | '\r'));
    if needs_quote {
        serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
    } else {
        value.to_string()
    }
}

pub fn serialize(meta: &Meta, body: &str) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", fmt(&meta.title)));
    out.push_str(&format!("category: {}\n", fmt(&meta.category)));
    out.push_str(&format!(
        "tags: [{}]\n",
        meta.tags
            .iter()
            .map(|t| t.replace(',', "，"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if !meta.description.is_empty() {
        out.push_str(&format!("description: {}\n", fmt(&meta.description)));
    }
    if !meta.updated.is_empty() {
        out.push_str(&format!("updated: {}\n", fmt(&meta.updated)));
    }
    if !meta.hotkey.is_empty() {
        out.push_str(&format!("hotkey: {}\n", fmt(&meta.hotkey)));
    }
    out.push_str("---\n\n");
    out.push_str(body.trim());
    out.push('\n');
    out
}

fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86400) as i64;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn order_path() -> PathBuf {
    templates_dir().join(".order.json")
}

fn load_order() -> Vec<String> {
    fs::read_to_string(order_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_order(ids: &[String]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(ids).map_err(|e| e.to_string())?;
    fs::write(order_path(), json).map_err(|e| e.to_string())
}

/// 把 ids 代表的这一组模板移到全局顺序的同一位置，其他模板相对顺序不变。
pub fn reorder(ids: &[String]) -> Result<(), String> {
    let mut order = load_order();
    let valid: Vec<String> = ids
        .iter()
        .filter(|id| safe_path(id).is_ok())
        .cloned()
        .collect();
    if valid.is_empty() {
        return Ok(());
    }
    let first = valid
        .iter()
        .filter_map(|id| order.iter().position(|x| x == id))
        .min()
        .unwrap_or(order.len());
    order.retain(|id| !valid.contains(id));
    let at = first.min(order.len());
    for (offset, id) in valid.iter().enumerate() {
        order.insert(at + offset, id.clone());
    }
    write_order(&order)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("md"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

fn read_one(path: &Path) -> Result<TemplateInfo, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let (mut meta, body) = parse(&text);
    let root = templates_dir();
    let id = path
        .strip_prefix(&root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");

    if meta.category.trim().is_empty() {
        meta.category = path
            .parent()
            .and_then(|p| p.strip_prefix(&root).ok())
            .and_then(|p| p.components().next())
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_else(|| "未分类".to_string());
    }

    let title = if meta.title.trim().is_empty() {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    } else {
        meta.title.clone()
    };

    let mtime = fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Ok(TemplateInfo {
        id,
        title,
        category: meta.category,
        tags: meta.tags,
        description: meta.description,
        updated: meta.updated,
        hotkey: meta.hotkey,
        body,
        mtime,
    })
}

fn safe_path(id: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(templates_dir()).map_err(|e| e.to_string())?;
    let target = fs::canonicalize(root.join(id)).map_err(|e| e.to_string())?;
    if !target.starts_with(&root) {
        return Err("非法模板路径".to_string());
    }
    Ok(target)
}

pub fn list() -> Vec<TemplateInfo> {
    let root = templates_dir();
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut items: Vec<TemplateInfo> = files.iter().filter_map(|p| read_one(p).ok()).collect();
    let order = load_order();
    items.sort_by(|a, b| {
        let ai = order.iter().position(|id| id == &a.id);
        let bi = order.iter().position(|id| id == &b.id);
        match (ai, bi) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.category.cmp(&b.category).then_with(|| a.title.cmp(&b.title)),
        }
    });
    items
}

pub fn read(id: &str) -> Result<TemplateInfo, String> {
    read_one(&safe_path(id)?)
}

pub fn save(id: &str, mut meta: Meta, body: &str) -> Result<TemplateInfo, String> {
    let path = safe_path(id)?;
    meta.updated = today();
    fs::write(&path, serialize(&meta, body)).map_err(|e| e.to_string())?;
    read_one(&path)
}

pub fn create(title: &str, category: &str) -> Result<TemplateInfo, String> {
    let safe_title = if title.trim().is_empty() {
        "未命名模板".to_string()
    } else {
        title.trim().to_string()
    };
    let cat = if category.trim().is_empty() {
        "未分类".to_string()
    } else {
        category.trim().to_string()
    };

    let dir = templates_dir().join(&cat);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let base: String = safe_title
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .take(60)
        .collect();
    let base = if base.trim().is_empty() {
        "template".to_string()
    } else {
        base
    };

    let mut file = dir.join(format!("{}.md", base));
    let mut n = 2;
    while file.exists() {
        file = dir.join(format!("{}-{}.md", base, n));
        n += 1;
    }

    let meta = Meta {
        title: safe_title,
        category: cat,
        tags: vec!["新模板".to_string()],
        description: "在这里写一句模板用途说明".to_string(),
        updated: today(),
        hotkey: String::new(),
    };
    let body = "请在这里编写你的提示词……\n\n可以用 {{变量名}} 标记需要每次修改的地方。";
    fs::write(&file, serialize(&meta, body)).map_err(|e| e.to_string())?;
    read_one(&file)
}

pub fn remove(id: &str) -> Result<(), String> {
    let path = safe_path(id)?;
    fs::remove_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_and_body() {
        let text = "---\ntitle: 测试\ncategory: 分类\ntags: [甲, 乙]\ndescription: 描述\n---\n\n正文第一行\n正文第二行";
        let (meta, body) = parse(text);
        assert_eq!(meta.title, "测试");
        assert_eq!(meta.category, "分类");
        assert_eq!(meta.tags, vec!["甲", "乙"]);
        assert_eq!(body, "正文第一行\n正文第二行");
    }

    #[test]
    fn parses_block_tags() {
        let text = "---\ntitle: 测试\ntags:\n  - 甲\n  - 乙\n---\n\n内容";
        let (meta, body) = parse(text);
        assert_eq!(meta.tags, vec!["甲", "乙"]);
        assert_eq!(body, "内容");
    }

    #[test]
    fn serialize_roundtrip() {
        let meta = Meta {
            title: "标题: 带冒号".to_string(),
            category: "效率工具".to_string(),
            tags: vec!["标签一".to_string(), "标签二".to_string()],
            description: "说明".to_string(),
            updated: "2026-11-28".to_string(),
            hotkey: String::new(),
        };
        let text = serialize(&meta, "提示词内容");
        let (parsed, body) = parse(&text);
        assert_eq!(parsed.title, meta.title);
        assert_eq!(parsed.tags, meta.tags);
        assert_eq!(body, "提示词内容");
    }

    #[test]
    fn lists_sample_templates() {
        let items = list();
        assert!(items.len() >= 10, "示例模板数量不足：{}", items.len());
        assert!(items.iter().any(|t| t.category == "写作润色"));
        assert!(items.iter().all(|t| !t.body.is_empty()));
    }

    #[test]
    fn create_save_remove_roundtrip() {
        let created = create("单元测试模板", "测试分类").unwrap();
        assert_eq!(created.title, "单元测试模板");
        let loaded = read(&created.id).unwrap();
        assert_eq!(loaded.body, created.body);

        let meta = Meta {
            title: "已改名".to_string(),
            category: "测试分类".to_string(),
            tags: vec!["测试".to_string()],
            description: String::new(),
            updated: String::new(),
            hotkey: String::new(),
        };
        let saved = save(&created.id, meta, "新的提示词").unwrap();
        assert_eq!(saved.title, "已改名");
        assert_eq!(saved.body, "新的提示词");
        assert_eq!(saved.tags, vec!["测试"]);

        remove(&created.id).unwrap();
        assert!(read(&created.id).is_err());
        let _ = fs::remove_dir(templates_dir().join("测试分类"));
    }
}
