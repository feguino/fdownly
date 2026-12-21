//! Live check (network): cargo run -p fdownly-core --example social_live -- <YouTube/Facebook/TikTok link> [format id]

use fdownly_core::{social, FDownlyCore};
#[tokio::main]
async fn main() {
    let link = std::env::args().nth(1).unwrap();
    let v = social::resolve(&link, &fdownly_core::network::Route::Any).await.unwrap();
    println!(
        "RESOLVED {} {:?}",
        v.title,
        v.formats.iter().map(|f| (&f.id, &f.label, f.size)).collect::<Vec<_>>()
    );
    let format = std::env::args()
        .nth(2)
        .unwrap_or_else(|| v.formats[0].id.clone());
    let dir = std::env::temp_dir().join(format!("fdownly-social-{}", uuid::Uuid::new_v4()));
    println!("Output: {}", dir.display());
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let core = FDownlyCore::new(dir.join("data")).await.unwrap();
    core.add_social_download(&link, &format, dir.join("out"), uuid::Uuid::nil())
        .await
        .unwrap();
    let t = std::time::Instant::now();
    while t.elapsed().as_secs() < 90 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let ds = core.get_all_downloads().await.unwrap();
        if ds.iter().all(|d| {
            matches!(
                d.status,
                fdownly_types::DownloadStatus::Completed | fdownly_types::DownloadStatus::Failed
            )
        }) {
            for d in ds {
                println!("STATE {:?} {:?} {:?}", d.status, d.size, d.error);
            }
            return;
        }
    }
    println!("timeout");
}
