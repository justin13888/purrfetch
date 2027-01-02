//! Finding columns in the `CREATE TABLE` statements the schema stores.

/// The position of `column` in a `CREATE TABLE` statement's column list,
/// matched case-insensitively. Table constraints after the columns are not
/// columns and end the search.
pub(super) fn column_index(create_sql: &str, column: &str) -> Option<usize> {
    let open = create_sql.find('(')?;
    let close = create_sql.rfind(')')?;
    let body = create_sql.get(open + 1..close)?;

    let mut definitions = Vec::new();
    let (mut depth, mut quote, mut start) = (0usize, None::<char>, 0usize);
    for (i, c) in body.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(c),
            (None, '[') => quote = Some(']'),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                definitions.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    definitions.push(&body[start..]);

    for (index, definition) in definitions.iter().enumerate() {
        let name = definition.trim_start();
        let first = name
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or_default();
        if ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"]
            .iter()
            .any(|k| first.eq_ignore_ascii_case(k))
        {
            return None;
        }
        if unquote(name).eq_ignore_ascii_case(column) {
            return Some(index);
        }
    }
    None
}

/// The leading identifier of a column definition, without its quotes.
fn unquote(definition: &str) -> &str {
    let mut chars = definition.chars();
    let close = match chars.next() {
        Some('"') => '"',
        Some('\'') => '\'',
        Some('`') => '`',
        Some('[') => ']',
        _ => {
            return definition
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or_default();
        }
    };
    let rest = &definition[1..];
    rest.find(close).map_or(rest, |end| &rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_columns_in_create_statements() {
        let sql = "CREATE TABLE ValidPaths (id integer primary key, \"path\" text, \
                   [hash] text check (length(hash) > 0), `sigs` text, ca text, \
                   foreign key (id) references x(id))";
        assert_eq!(column_index(sql, "id"), Some(0));
        assert_eq!(column_index(sql, "path"), Some(1));
        assert_eq!(column_index(sql, "HASH"), Some(2));
        assert_eq!(column_index(sql, "sigs"), Some(3));
        assert_eq!(column_index(sql, "ca"), Some(4));
        assert_eq!(column_index(sql, "foreign"), None);
        assert_eq!(column_index(sql, "references"), None);
    }
}
