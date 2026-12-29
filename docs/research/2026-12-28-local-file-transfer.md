# Local file transfer research

Date: 2026-12-28

Issue: https://github.com/AbelHristodor/lumen/issues/13

## Question

How can people in the hall scan a QR code and send media to Lumen over the local network? Which way is the fastest?

Speed is read here as transfer speed on the LAN first. No app install for the sender comes second.

## Verdict

Build a small HTTP upload page inside Lumen. The QR code holds its URL. The sender uses the phone browser. Each file streams over one direct TCP connection into the media folder.

This is the fastest path that needs nothing installed on the phone. Every other option is slower or needs an app or needs a server on the Internet.

Do not add resumable or parallel uploads until hall tests show a need. Parallel uploads do not make a slow Wi-Fi link faster.

No speed test was run. The speed ranks below come from the transfer path of each option.

## What the repo already gives

* The issue body is older than the code. The Program tab now has a media explorer that lists any folder and has a Refresh. So a received file only needs to land in the folder of `Config.media_dir`.
* Lumen has no server and no upload page today.
* Iced 0.14 has a QR code widget behind its `qr_code` feature. `crates/sda-app/Cargo.toml` does not enable it yet. No QR crate needs to be added.
* `Cargo.lock` has Tokio 1.54.1 and Hyper 1.13.0 and hyper-util 0.1.21. Hyper is there only through other crates. No server crate such as Axum is in the tree.
* `sda-app` declares Tokio with `rt` and `time`. A server needs `net` and `fs` too.
* Plain HTTP needs no TLS. So the server adds no native library and `link_test.rs` stays green.
* `crates/sda-core/src/media.rs` lists the extensions Lumen can show. That list is the upload filter.

## Options

| Option | Transfer speed | Sender friction | New dependencies | Main risk |
|---|---|---|---|---|
| Lumen HTTP upload page | Fastest expected. One direct TCP hop on the LAN | Lowest. Scan and use the browser | A server crate or Hyper used directly. The Iced QR feature. Tokio `net` and `fs` | Plain HTTP is not private on a shared network |
| PairDrop style WebRTC | Fast when the data channel is direct. A relay is slower | Low. Browser on both ends | A WebRTC peer in Lumen and a signaling server | Much more work. Hall Wi-Fi can block the direct path |
| LocalSend receiver | Fast. Direct HTTP or HTTPS over TCP | Medium. The sender installs LocalSend | The LocalSend protocol with discovery and certificates | Sender needs the app. No QR flow |
| Magic Wormhole | Varies. A relay is slower | High. The sender runs a client and types a code | Protocol and client code | Needs rendezvous and relay servers |
| croc | Fast when direct | Medium. It has a browser sender | croc as a receiver | The browser path is not a LAN only transfer |
| iroh and sendme | Fast between native apps | High. The sender needs a native tool | iroh and its blob protocol | A browser can only reach iroh through a relay |
| AirDrop or Quick Share | Fast | Low when both devices support it | One integration per platform | No public API lets a desktop app receive into its own folder on all three systems |
| Bluetooth | Slow for large media | Medium. Pairing and accept steps | OS specific code | Wrong tool for videos |
| WebTransport over HTTP/3 | Could be fast | Medium | An HTTP/3 server and TLS | Needs a secure context and a trusted or pinned certificate |
| Dropbox File Request | Slowest. Up to the Internet then back down by sync | Low. A link and no account | None in Lumen | Needs Internet. The size limit depends on the plan |

### Notes on the other options

* PairDrop uses a signaling server to set up WebRTC. Files go direct when a direct path exists and through a relay when it does not. Lumen would have to be a WebRTC peer.
* LocalSend finds devices by UDP multicast and transfers over HTTP or HTTPS with certificate fingerprints. Lumen could speak it. The sender still needs the LocalSend app.
* The iroh docs say a browser cannot open a direct connection. It goes through a relay.
* WebTransport needs HTTPS. Its certificate hash option does not turn an HTTP page on a LAN address into a secure origin.

## Recommended option

A short lived HTTP server in Lumen. The share panel shows a QR code with the server URL and a random token.

### Server

Two ways to build it:

* Axum. Its multipart extractor reads each field as a stream and its repo has an example that writes an upload to disk. It is a new dependency.
* Hyper directly. It is already in the tree. The page then sends each file as a raw request body from a few lines of script. That skips the multipart parser and gives a progress bar. This design is not tested.

Either way the body streams to disk in chunks. Never hold a whole file in memory.

### What limits the speed

One streamed TCP upload should use what the link gives. The limits are the Wi-Fi and the access point load and then the disk. A benchmark on real hall equipment is still needed.

A dropped connection restarts the file. The tus protocol adds resume through upload offsets. Add it only when users report dropped large transfers.

## Hall pitfalls

### Firewalls

* macOS can show an alert on the first incoming connection of an app that is not yet allowed.
* Windows Firewall can show a prompt for an app that listens. A user who is not an administrator may be blocked until an administrator adds a rule.
* Linux has no single prompt. It depends on the distribution. Ubuntu ships UFW turned off.
* Never change firewall rules silently. Show a clear message when phones cannot connect.

### Guest Wi-Fi

Guest Wi-Fi often isolates clients from each other. Then a phone cannot reach the Lumen computer on the same network name. No code fixes that.

A hotspot from the operator computer is a possible fallback. It can drop the computer from its normal Wi-Fi. It was not tested on any platform. Do not promise it.

### HTTP and HTTPS

A LAN address over HTTP is not a secure origin. A plain file input and a same origin upload need no secure context, so they work. The phone camera scans the QR code, so the page needs no camera access.

Plain HTTP does not encrypt the file or the token. Anyone who can watch the network can read both. A self signed certificate gives browser warnings on every phone. A public certificate is hard to get for a private address that changes.

### iPhone and Android

* The file input opens the system picker. The sender can choose Files or Photos.
* Safari on iOS can convert what comes from Photos. A WebKit change keeps the original image format only when the input accepts every type or all images. Video is still converted for compatibility. So do not set a narrow `accept` list. Ask people to pick from Files when they need the exact original.
* Keep the browser in the foreground during a large upload. What happens to an upload in a background tab was not verified on iOS or Android.
* No browser file size limit was verified. Lumen should enforce its own cap while it streams.

### Address in the QR code

Put the LAN IP address in the QR code. A computer can have Wi-Fi and Ethernet and VPN and virtual adapters. Pick the active LAN address and show it in the panel. Let the operator choose when it is not clear.

A `.local` name is nicer but must not be the only path. Android and Apple systems both resolve `.local` names. That does not prove every browser and network does. Multicast often fails on guest networks.

Apple says Safari traffic to the local network needs no Local Network permission prompt.

### Security on a shared network

* Run the server only while the share panel is open.
* Make a new random token for each session and put it in the URL.
* Stop the server and drop the token when the panel closes.
* Bind to the chosen LAN address and not to every interface.
* Clean the file name. Never use a path from the sender.
* Accept only the extensions of `media::kind_of`.
* Enforce a size cap while receiving.
* Write to a hidden temp name in the target folder. Rename when the upload is complete. The explorer skips hidden names so it never lists a partial file.
* Never overwrite an existing file silently.

The extension is a filter. It does not prove the content is safe.

## Smallest version worth building

* A Share button in the media explorer opens a panel with the QR code.
* The listener runs while the panel is open.
* Files go to the Lumen folder. Opening the panel shows that folder in the explorer.
* The page has one file input for many files and an Upload button.
* Uploads stream to hidden temp files and are renamed when complete.
* Only known media extensions. A fixed size cap. No overwrite.
* The explorer reads its folder again after each upload.

Left out: resume and parallel uploads and HTTPS and mDNS names and a hotspot and the LocalSend protocol.

## Decisions

Made by the owner on 2026-12-28.

* Plain HTTP is fine. No TLS.
* Uploads go to one Lumen folder. The explorer opens that folder by default. Today it opens the home folder when `Config.media_dir` is not set.
* Axum is the server crate.
* Only the LAN page is built now. The cloud link and WebRTC are not. Decided on 2026-12-29.
* The browser shows a small Not Secure text for the page. Chrome 154 warns before HTTP pages only for public sites, so a local address opens with no warning page.
* The plan is `docs/superpowers/plans/2026-12-28-receive-files.md`. Its Security section lists the threats and the accepted risks.

## Open questions

* Where does the Lumen folder live?
* How large is the largest expected video? That sets the size cap.
* Does the hall Wi-Fi isolate clients? One test with a phone answers it.

## Not verified

* No LAN benchmark compared HTTP with WebRTC or LocalSend.
* An upload in a background tab on iOS Safari and Android Chrome.
* A maximum upload size in the phone browsers.
* The hotspot fallback on macOS and Windows and Linux.
* `.local` names in every phone browser.
* The effect of the `accept` attribute on video conversion on a real iPhone.
* Firewall prompts on Linux distributions.
* The raw body upload over Hyper.
* Most source pages were read by the research agent. Only the repo facts and the WebKit change and the iroh browser limit were checked a second time.

## Sources

Checked on 2026-12-28.

* Axum streaming upload example: https://github.com/tokio-rs/axum/blob/main/examples/stream-to-file/src/main.rs
* Axum multipart docs: https://docs.rs/axum/latest/axum/extract/struct.Multipart.html
* Iced 0.14 QR widget: https://docs.rs/iced_widget/0.14.0/iced_widget/qr_code/struct.QRCode.html
* MDN form upload guide: https://developer.mozilla.org/en-US/docs/Learn_web_development/Extensions/Forms/Sending_and_retrieving_form_data
* MDN secure contexts: https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts
* MDN WebTransport: https://developer.mozilla.org/en-US/docs/Web/API/WebTransport
* tus protocol: https://tus.io/protocols/resumable-upload
* PairDrop technical documentation: https://github.com/schlagmichdoch/PairDrop/blob/master/docs/technical-documentation.md
* PairDrop FAQ: https://github.com/schlagmichdoch/PairDrop/blob/master/docs/faq.md
* LocalSend protocol: https://github.com/localsend/protocol
* Magic Wormhole: https://github.com/magic-wormhole/magic-wormhole
* croc: https://github.com/schollz/croc
* croc browser transfer: https://getcroc.com/blog/browser-meets-terminal
* sendme: https://github.com/n0-computer/sendme
* iroh browser support: https://docs.iroh.computer/deployment/wasm-browser-support
* WebKit file input change: https://github.com/WebKit/WebKit/commit/0f76043f78527099a8af73cff7e76c489fd79568
* Apple Mac firewall help: https://support.apple.com/guide/mac-help/change-firewall-settings-on-mac-mh11783/mac
* Windows Firewall rules: https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules
* Ubuntu firewall guide: https://documentation.ubuntu.com/server/how-to/security/firewalls
* Android DNS resolver: https://source.android.com/docs/core/ota/modular-system/dns-resolver
* RFC 6762 Multicast DNS: https://www.rfc-editor.org/rfc/rfc6762.html
* Apple local network privacy: https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy
* Android Quick Share help: https://support.google.com/android/answer/13801258
* Dropbox File Requests: https://help.dropbox.com/share/create-file-request
* Dropbox upload limits: https://help.dropbox.com/sync/upload-limitations
