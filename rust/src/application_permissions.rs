pub(crate) fn requested(base: &str, client: &str, extra: &[&str]) -> Option<String> {
    let id = client.strip_prefix("sdk-")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        || extra.is_empty() || extra.len() > 32 {
        return None;
    }
    let mut scopes: Vec<&str> = base.split(' ').collect();
    for &s in extra {
        let name = s.strip_prefix("app.")?;
        if name.len() > 123 || !name.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b)) {
            return None;
        }
        if !scopes.contains(&s) { scopes.push(s); }
    }
    Some(scopes.join(" "))
}

pub(crate) fn granted(scope: &str, given: Option<&str>) -> bool {
    let Some(value) = given else { return false };
    let mut asked: Vec<_> = scope.split(' ').collect();
    let mut actual: Vec<_> = value.split(' ').collect();
    asked.sort_unstable();
    actual.sort_unstable();
    actual == asked
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "blackboard.read blackboard.write";

    #[test]
    fn explicit_only() {
        let request = requested(BASE, "sdk-demo", &["app.report", "app.report"]).unwrap();
        assert_eq!(request, format!("{BASE} app.report"));
        assert!(granted(&request, Some("app.report blackboard.write blackboard.read")));
        assert!(!granted(&request, None));
        assert!(!granted(&request, Some(BASE)));
        assert!(!granted(&request, Some(&format!("{request} app.other"))));
        assert!(!granted(&request, Some(&format!("{request} app.report"))));
    }

    #[test]
    fn reject_invalid() {
        for name in ["app.", "blackboard.decide", "app.a app.b", "app.%20", "app.é", "app.a\\n"] {
            assert!(requested(BASE, "sdk-demo", &[name]).is_none());
        }
        assert!(requested(BASE, "sdk-demo", &[]).is_none());
        assert!(requested(BASE, "sdk-demo", &["app.a"; 33]).is_none());
        assert!(requested(BASE, "mcp-other", &["app.read"]).is_none());
    }
}
