# Privacy Policy

Last updated: December 21, 2026

FDownly is a download manager that runs on your computer. It has no accounts, no analytics, no advertising and no telemetry. This policy explains what FDownly keeps and which connections it makes.

## What FDownly stores on your computer

- **Your downloads:** links, file names, destination folders, sizes, progress, queues, categories, packages, mirrors and checksums.
- **Statistics:** how much you downloaded per day and site, how fast, and how many downloads finished or failed. They hold the names of sites, not links or file names. Clear them or turn them off in View ▸ Statistics.
- **Settings and history:** your settings, the activity log and the links in the Link Collector.
- **Torrents:** the magnet link or a copy of the .torrent file, the files you picked, and how much FDownly has uploaded. FDownly also keeps a list of DHT nodes (other computers in the torrent network) so it can find peers faster the next time it starts. The list of peers you are connected to is not saved.
- **Browser cookies:** when the browser extension hands over a download, it can include the cookies your browser has for that link, so the download works with your sign-in. They are stored with that download and sent only to the site they came from.
- **Passwords:** saved logins and saved archive passwords are kept in your system's credential store (Windows Credential Manager, macOS Keychain or the Secret Service on Linux), not in FDownly's own files. If no credential store is available, saved logins are kept in FDownly's database on your computer, and Settings tells you so.

This data is kept in FDownly's data folder, or in the `data` folder next to the program in portable mode. It is not sent anywhere.

## Connections FDownly makes

- **The sites you download from**, and any mirrors you add, to fetch your files.
- **Other people's computers, for torrents.** See the next section.
- **Optional video tools** use GitHub release metadata and downloads when you install or update them. Automatic installation and background checks are off by default. You can change both under Settings → Dependencies. Tools such as yt-dlp contact the video site when you request formats, subtitles or a playlist. FDownly gives yt-dlp the link of the page, for the video sites it supports, and no cookies.
- **The site behind a link you paste** in New Download, to see whether it is a file or a page that lists files. For GitHub releases and Hugging Face pages, their public programming interfaces are asked for the list.
- **GitHub**, when FDownly checks for a new version. GitHub sees your IP address, as with any website. You can turn off automatic update checks in Settings.
- **Help links** open in your web browser.

FDownly sends nothing else over the internet. While you play an unfinished download, FDownly passes it to the player through an address that only programs on your computer can reach.

## Torrents

Torrents work differently from other downloads: instead of fetching a file from one site, FDownly exchanges pieces of it directly with other people who have the same torrent ("peers"). FDownly joins the torrent network only once you use torrents: the first time you open one, or when FDownly starts while a torrent is still downloading or sharing. It then stays connected to the network until you quit FDownly, even after the torrent stops. While it is connected:

- **Peers, trackers and the DHT network see your IP address and which torrent you are downloading or sharing.** This is how BitTorrent works, and anyone taking part in the same torrent can see it. FDownly's proxy setting does not apply to torrents. The network adapter setting does: with your VPN's adapter chosen there, torrents connect only through the VPN, and stop when it drops.
- **Trackers** named in the torrent are asked for a list of peers. Some torrents name none.
- **DHT** (on by default) finds peers without a tracker. While it is on, FDownly also answers other computers' DHT requests. You can turn it off in Settings ▸ Torrents, but most magnet links then cannot find peers.
- **Local peer discovery** announces the torrents you are running on your local network, so peers there can connect directly.
- **Incoming connections:** FDownly listens on a port so peers can connect to you. If you turn on UPnP in Settings ▸ Torrents (off by default), FDownly also asks your router to open that port.
- **Sharing (seeding):** while a torrent downloads, and after it finishes, FDownly uploads pieces of it to other peers. By default it keeps sharing a finished torrent until it has uploaded as much as it downloaded (ratio 1.0), then stops. You can change the ratio, set it to 0 to stop as soon as a download finishes, limit the upload speed, or press **Stop seeding** at any time.

If you do not want others to see your IP address, do not use torrents without a VPN.

## Network adapter

With a network adapter chosen in Settings ▸ Proxy, downloads, link checks, video lookups and torrents use that adapter only. Two things do not: your system looks up the names of sites as it does for any program, and updates of the app and its tools can use any adapter.

## The browser extension

The extension talks only to FDownly on your own computer. It needs to be paired with the app first. When your browser starts a download that FDownly can take, the extension gives FDownly the link, the page it came from and the cookies for that link. FDownly then asks the site whether it can get the file, before you confirm anything. If it cannot, the download stays in your browser and FDownly does not save the cookies. The extension does not record your browsing. When you use its video button, it gives FDownly the link of the page, without cookies. When you click a magnet link, the extension passes the link to FDownly, which asks you before adding it; no cookies are sent with magnet links.

## The clipboard

Clipboard watching is off by default. When you turn it on, FDownly looks for download links in the text you copy. The clipboard is read on your computer and its contents are not stored unless you add the links.

## Removing your data

Delete a download, a login or a password in FDownly to remove it. Removing a torrent also removes its saved .torrent file. To remove everything, uninstall FDownly, delete its data folder, and remove the entries named "FDownly" from your system's credential store.

## Changes to this policy

If this policy changes, the new version will be included with the update and the date above will change.

## Contact

Questions about this policy can be raised as an issue in the project's [GitHub repository](https://github.com/feguino/fdownly/issues).
