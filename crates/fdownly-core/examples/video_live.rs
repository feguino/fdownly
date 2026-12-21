//! Live check (network): cargo run -p fdownly-core --example video_live -- <links…>
//! Prints what each video page or playlist offers; downloads nothing.

use fdownly_core::{network::Route, social};

#[tokio::main]
async fn main() {
    let links: Vec<String> = std::env::args().skip(1).collect();
    let all = links.into_iter().map(|link| async move {
        let list = url::Url::parse(&link).is_ok_and(|u| social::is_playlist(&u));
        if list {
            let found = social::playlist(&link, &Route::Any).await;
            return match found {
                Ok(p) => format!("{link}\n  {} \"{}\": {} videos, {:?}", p.site, p.title, p.entries.len(), p.entries.first()),
                Err(e) => format!("{link}\n  {e}"),
            };
        }
        match social::resolve(&link, &Route::Any).await {
            Ok(v) => {
                let formats: Vec<_> = v.formats.iter().map(|f| format!("{}={}", f.id, f.label)).collect();
                format!("{link}\n  {} \"{}\": {}", v.site, v.title, formats.join(", "))
            }
            Err(e) => format!("{link}\n  {e}"),
        }
    });
    for line in futures::future::join_all(all).await {
        println!("{line}");
    }
}
