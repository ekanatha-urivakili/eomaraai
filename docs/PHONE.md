# Use Eomara AI on your iPhone

There are two ways to reach the app from a phone. You can use both.

| | At home | Anywhere |
| --- | --- | --- |
| How | `https` on your own Wi-Fi, with a certificate made on your Mac | A Cloudflare Tunnel |
| Address | `https://<name of your Mac>.local:5343/app/` | `https://chat.example.com/app/` |
| Needs | A profile on each phone | A Cloudflare account and a domain that it manages |
| Who can read the traffic | Only your devices | Also Cloudflare, which decrypts it on the way |

The Mac has to be awake and running the app. Chats, pictures and models stay on it.

When **Pilot** is switched on at the Mac, your phone can also answer its approval prompts (including risky steps that require a button press) and switch Pilot off at any time — though new Pilot requests can only be started at the Mac itself.

## At home, with a local certificate

1. On the Mac, run:

   ```bash
   bash scripts/https.sh
   ./start.sh
   ```

   macOS asks for your password once, to trust the new certificate authority. If it asks whether `eomara` may accept incoming connections, allow it.

2. Send `~/.local/share/eomara/tls/ca.crt` to the iPhone with AirDrop. The script shows it in Finder. Send only this file: `ca.key` next to it is secret.
3. On the iPhone, open **Settings → General → VPN & Device Management**, choose **Eomara AI Rust CA** and tap **Install**.
4. Open **Settings → General → About → Certificate Trust Settings** and turn on **Eomara AI Rust CA**. Without this step Safari says that the connection is not private.

   A certificate from before December 2026 is called **EminentAI Rust CA**. It still works. `bash scripts/https.sh phone` prints the name that yours has.
5. On the same Wi-Fi, open the address in Safari. Tap **Share → Add to Home Screen**, keep **Open as Web App** on, and tap **Add**.
6. Open the new icon and sign in. The installed app has its own session. Without a password, use a pairing code: on the Mac, open **All tools → Security → Pair a phone or tablet → Get code**, and on the phone tap **Use pairing code**.
7. Let the phone use Face ID, Touch ID or its fingerprint from then on. After a pairing code the app offers it at once. Otherwise open **All tools → Security → Passkeys → Add** on the phone.

The authority can only sign certificates for this one Mac's name. A certificate for any other site, or for an IP address, is refused, even if someone copies the key. The server certificate lasts 397 days, and `./start.sh` replaces it in the last 30.

Every device on your Wi-Fi can now open the sign-in page. They can also make an account of their own. It never sees your data and is never the administrator, but it uses the models of your Mac and the provider keys that you stored. Do this only on a network of people that you trust.

To stop, run `bash scripts/https.sh off` and then `./start.sh`, and remove the profile from the iPhone.

## Anywhere, with a Cloudflare Tunnel

The tunnel connects from your Mac to Cloudflare, so no port is opened on your router.

**Before you start:** Cloudflare decrypts the traffic and could read your chats. If they must stay between your devices, use the address at home only.

You need a Cloudflare account and a domain that it manages. The steps use `chat.example.com`; put your own address there. Use one level below the domain: `chat.home.example.com` needs an extra certificate. Cloudflare moves its menus from time to time; the names here are from December 2026.

1. **Protect the address first**, so that strangers never reach the sign-in page. Everyone who reaches it can make an account and use your models and provider keys. In the [Cloudflare dashboard](https://dash.cloudflare.com), open **Zero Trust → Access controls → Applications → Create new application → Self-hosted and private**. Add the public hostname `chat.example.com`, and an **Allow** policy that includes only your own email address.
2. Open **Networking → Tunnels → Create Tunnel** and give it a name. Cloudflare shows an install command. Copy it, but do not run it: the app brings its own connector.
3. On the Mac, run this and paste the command when it asks. It keeps only the token:

   ```bash
   bash scripts/tunnel.sh https://chat.example.com
   ```

4. Restart the app (`./start.sh`), then connect with `bash scripts/tunnel.sh start`. Back in Cloudflare, continue when the tunnel is connected. Open the tunnel, then **Routes → Add route → Published application**, and enter `chat.example.com` with the service URL `http://host.docker.internal:5310`. Cloudflare makes the DNS record. Add nothing else to this tunnel.
5. On the iPhone, open `https://chat.example.com/app/` in Safari, pass the Cloudflare check, sign in, and add the app to the Home Screen as above.

Turn on two-step verification, under All tools, Security, too, as this address is on the internet.

A quick tunnel (`trycloudflare.com`) does not work: it does not support Server-Sent Events, which carry a reply while it is written.

When the Access session ends, the app cannot reach the Mac until you pass the check again. Close the app and open it again to get there. A session lasts 24 hours. A longer **Session Duration** in the Access application, up to one month, makes this rarer.

To stop, run `bash scripts/tunnel.sh off` and delete the tunnel in the dashboard.

## Good to know

- **Each address is separate.** You sign in on each one, and a passkey works only on the address where you created it. Add one on each.
- **Links in reset emails** lead to `localhost`, so open them on the Mac.
- **Chatting needs the Mac.** Without a connection the app opens and says so. Nothing private is stored for offline use.
- **Agents and project folders work from the phone too.** Approving each change works there as on the Mac.
- **Voice input works** on the `https` address. The recording is turned into text on the Mac.
- Keep the app open while it makes a picture, GIF or video. iOS stops an app in the background, and the work stops with it.

## When it does not work

| What you see | What to do |
| --- | --- |
| "This works only on the computer where Eomara AI runs", or "Open this page at its local address" | Connecting GitHub, the editor extension, the command line, the terminal and requests to Pilot work only at `http://localhost:5310/app/`. The address decides, so this also shows up on the Mac itself when you use the address for the phone there. No model or key is missing. Follow the link, and sign in there once. |
| "This connection is not private" | Do step 4 of the certificate setup. |
| Safari cannot open the page, or the connection was lost | Type the whole address, with `https://` and with the name of the Mac, not its IP address. |
| It still does not open | Look under All tools, Logs on the Mac. `lan_refused` means that the phone reached the Mac but did not accept the certificate: do steps 3 and 4 again. No such line means that the phone does not reach the Mac: check the Wi-Fi, a VPN and the firewall, as below. |
| The Home Screen icon is still the old one | iOS keeps the picture from the day you added it. Remove the icon and add it again. |
| Safari cannot find the server | Use the same Wi-Fi and turn off a VPN. Guest networks often block devices from each other. |
| The page loads on the Mac but not on the phone | Allow `eomara` in **System Settings → Network → Firewall**. |
| Error 1033 from Cloudflare | The Mac is not connected. Wake it and run `./start.sh`. **Networking → Tunnels** shows the status. Some networks block the outgoing port 7844. |
| Error 502 from Cloudflare | The tunnel is connected but does not find the app. The service URL must be exactly `http://host.docker.internal:5310`. |
| Something else about the tunnel | Run `docker compose --profile tunnel logs cloudflared`. "Provided Tunnel token is not valid" means that you should run `scripts/tunnel.sh` again. |
| "host not allowed" | The address in Cloudflare and the one you gave to `scripts/tunnel.sh` differ. Run the script again with the right one. |
| Cloudflare asks for a code, but no email arrives | It shows the same message for an address that is not allowed, so compare yours with the Allow policy. If codes are not offered, add **One-time PIN** under **Zero Trust → Integrations → Identity providers**. |
| "This installation needs its setup_token" | The engine is an old one. Run `./start.sh`. New accounts need no token any more. |
| No button for Face ID or a passkey | Browsers allow passkeys only at `https` and at a name, not at an IP address. |
| Security says that something works only on the computer | A profile without a lock can be changed only there. Add a lock on the Mac, and the phone can confirm changes too. |

**The Mac has another name:** the certificate is for the old one. Delete `~/.local/share/eomara/tls`, run `bash scripts/https.sh` again, and install the new `ca.crt` on the phone in place of the old profile.
