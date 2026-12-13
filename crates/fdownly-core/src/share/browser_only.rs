//! Sites whose files FDownly cannot get on its own. Their links are known so that
//! the download says what to do, instead of saving the web page.

/// The site's name and why, for a link that opens one of its pages. Addresses
/// of files, which the browser extension passes on, are not such links.
pub(super) fn reason(url: &url::Url) -> Option<(&'static str, &'static str)> {
    const VISITORS: &str = "it only gives files to a web browser";
    const LATER: &str = "its links are not supported yet";
    let first = url.path_segments().and_then(|mut p| p.next()).unwrap_or("");
    Some(match url.host_str()?.trim_start_matches("www.") {
        "4shared.com" if url.path().ends_with(".html") || first == "folder" => ("4shared", "it only gives files to people who are signed in"),
        "gofile.io" if first == "d" => ("GoFile", VISITORS),
        "1fichier.com" if url.query().is_some() && first.is_empty() => ("1fichier", VISITORS),
        "1drv.ms" => ("OneDrive", LATER),
        "we.tl" => ("WeTransfer", LATER),
        "wetransfer.com" if first == "downloads" => ("WeTransfer", LATER),
        "swisstransfer.com" if first == "d" => ("SwissTransfer", LATER),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::ShareLink;

    #[test]
    fn pages_are_refused_and_files_are_not() {
        for (url, site) in [
            ("https://www.4shared.com/zip/abc/a.html", "4shared"),
            ("https://gofile.io/d/abc", "GoFile"),
            ("https://1fichier.com/?abc&af=1", "1fichier"),
            ("https://1drv.ms/u/s!abc?e=x", "OneDrive"),
            ("https://we.tl/t-abc", "WeTransfer"),
            ("https://wetransfer.com/downloads/abc/def", "WeTransfer"),
            ("https://www.swisstransfer.com/d/abc", "SwissTransfer"),
        ] {
            let error = ShareLink::parse(url).unwrap().err().unwrap().to_string();
            assert!(error.starts_with(site) && error.contains("extension"), "{error}");
        }
        for url in [
            "https://dc1.4shared.com/download/abc/a.zip?tsid=1",
            "https://store1.gofile.io/download/web/abc/a.zip",
            "https://a-1.1fichier.com/c123",
            "https://download.wetransfer.com/eugv/abc/a.zip?token=1",
            "https://dl-abc.swisstransfer.com/api/download/a/b",
        ] {
            assert!(ShareLink::parse(url).is_none(), "{url}");
        }
    }
}
