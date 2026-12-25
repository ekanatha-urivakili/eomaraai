# Architecture: Eomara AI for iPhone, iPad, Android and a second Mac

**Status:** proposed on 25 December 2026. Nothing in this document is built yet, except where it says "exists".
**Scope:** a new `apps/mobile`, small changes in `packages/ui`, and new endpoints in `crates/eomara-core`.
**Goal:** an app that you build yourself and put on your own phones and tablets, without a store.

## 1. Summary

The app is a **thin native shell around the web app that your Mac already serves**. SwiftUI on Apple devices, Kotlin on Android. The Mac keeps doing all the work: models, agents, files and data stay there.

The native part does what a web page cannot do on a phone:

| Native part | Why it is worth an app |
|---|---|
| Pairing with a QR code | Today a phone needs a certificate profile, a trust switch, an address and a code. This becomes one scan |
| Private trust | The app trusts the certificate authority of your Mac by itself. Nothing is installed in the system |
| Staying signed in | A key in the secure chip renews the session. Today it ends after 30 days, and pairing again needs the Mac |
| Notifications | An agent that waits for your approval can reach you when the app is closed |
| Share sheet, Face ID, saving files | Normal behaviour of a phone app |

### What you need to know about installing it

**Android is simple. iPhone and iPad are not**, because Apple decides who may install.

| | How you share the file | Lasts | Cost |
|---|---|---|---|
| **Android** | Send the `.apk` with Quick Share, USB or any messenger, and tap it | Until you remove it | Free |
| **iPhone and iPad, free Apple account** | No file to share. Xcode installs over a cable or Wi-Fi | **7 days**, then again. At most 3 devices | Free. No push notifications |
| **iPhone and iPad, Apple Developer Program** | An `.ipa` for devices that you registered, installed with Device Hub of Xcode or Apple Configurator. Sending it by AirDrop only stores the file | About a year | Yearly fee |
| **Same, with TestFlight** | An invitation. The easiest one for a phone that is not beside you | 90 days for each build | In the yearly fee |
| **Mac** | A `.dmg`. The desktop app exists already | Until you remove it | Free |

**Recommendation:** start with Android and the free Apple account. Join the Apple Developer Program when you want the app on an iPhone every day, because a new install each week gets old quickly. Section 9 has the details and the steps.

### One thing to fix first

**Repaired since this document was written:** a phone that is paired with a profile without a password could make sensitive changes on the Mac, such as registering a local program as a tool server. The engine now answers `403 only_here`. See section 7.1.

## 2. What exists, and what was tried

### 2.1 Parts that the app builds on

| Part | Where | Use in the app |
|---|---|---|
| Pairing codes: 8 characters, 5 minutes, one use | `auth.rs` (`pair_create`, `pair_redeem`) | Goes into the QR code |
| https on the own network, with a private authority for one name | `lan.rs`, `scripts/https.sh` | The way in at home |
| Remote devices are told apart from this computer | `lan::Peer`, `server::from_here`, `host::Here` | Decides what a phone may do |
| Replies that go on without a listener, with `Last-Event-ID` and a snapshot | `chat.rs` (`events`, `snapshot`) | A reply survives a locked phone |
| Approvals bound to a digest of the exact action | `agents.rs` (`approve`) | Same approval on the phone |
| Layout for phones and tablets, keyboard, dark mode | `packages/ui` | Used as it is |
| Checks of P-256 signatures, QR codes as rows of 0 and 1 | `passkeys.rs`, `auth.rs` (`totp_setup`) | Device keys and the pairing picture need no new library |

### 2.2 Results of a test on iOS 27.3

The design depends on one question: can an app trust the authority of the Mac alone, for the whole web view? I built a small throwaway app and ran it in the simulator against the real engine 1.1.0, with temporary data and a fake model.

| Case | Result |
|---|---|
| Right authority, trusted only inside the app | Works: page, scripts, `fetch`, session cookie, a chat, and a reply over Server-Sent Events up to `done` |
| Authority not added | Refused (`-1202`) |
| Another authority | Refused |
| Same certificate under another host name, normal settings | Refused by App Transport Security (`-1200`), even though the app accepted the certificate |
| The same, with an exception for that domain | Works |
| `URLSession` to the `.local` name | Refused with `PolicyDenied`, while the web view loaded the same name |
| Microphone in the web view | Appears only when the app declares why it needs it |
| An app without the scene life cycle | Crashes at start with the iOS 27 SDK |

What follows from that:

- **No certificate profile is needed on an iPhone.** This is the main gain over the web app on the Home Screen.
- **Native requests need the Local Network permission, the web view does not.** Apple documents this in TN3179. Pairing, sharing and notifications are native, so the app asks at the first scan and explains a refusal.
- The simulator does not model that permission fully. A real iPhone has to confirm the prompt.

**Android was not tried.** This Mac has no Java, no Android SDK and no Android Studio. Section 10, phase 0 lists what must be proved there, with a fallback.

## 3. Requirements

| # | Requirement | Design | Phase |
|---|---|---|---|
| F1 | Connect a phone in under a minute | LLD-1 | 1 |
| F2 | Everything that the web app offers remotely | HLD-3 | 1 |
| F3 | Stay signed in, and be removable from the Mac | LLD-2, LLD-3 | 1 |
| F4 | A reply goes on while the phone is locked | LLD-4 | 1 |
| F5 | Approve or decline a step of an agent | LLD-5 | 1 |
| F6 | Notifications when the app is closed | LLD-6, LLD-7 | 3 |
| F7 | Share text, links, pictures and files into a chat | LLD-8 | 2 |
| F8 | Work away from home | LLD-9 | 2 |
| F9 | Pictures and videos are finished without the phone | LLD-10 | 3 |
| F10 | Save and open files | LLD-11 | 1 |
| F11 | Install and update without a store | LLD-12 | 1 |

| Quality | Target |
|---|---|
| Private data | No chat, file or answer is stored on the phone. Keys stay in the secure chip. A notification that passes through Apple holds no content |
| Trust | Only the authority from the QR code counts. No "continue anyway" |
| Start | The first screen in 2 seconds at home. "Your Mac cannot be reached" within 6 seconds otherwise |
| Compatibility | An app that is a year old still opens a newer engine, because the screens come from the Mac |
| Accessibility | VoiceOver, TalkBack and large text on all native screens |

**Not planned:** models on the phone, reading chats offline, an app store, starting Pilot from a phone. The last one is a rule of `SECURITY.md`.

### What works on a phone

| Works | Only at the Mac |
|---|---|
| Chats, voice, documents, knowledge, memory, search | Connecting GitHub |
| Agents, approvals, folders, reviews, planned tasks | Terminal, command line, editor extension |
| Pictures, GIFs, videos, Carousel Studio | Starting Pilot, seeing its pictures, changing its settings |
| Answering Pilot and switching it off | Making a pairing code, switching profiles, the password lock |

The engine decides this (`host::Here`), and the app changes nothing about it.

## 4. High-level design

### HLD-1. The system and its surroundings

```mermaid
flowchart LR
    owner(["You"])
    subgraph devices["Your devices"]
        ios["iPhone and iPad app<br/>SwiftUI"]
        android["Android app<br/>Kotlin"]
        mac2["Second Mac<br/>same SwiftUI code"]
    end
    subgraph mac["Your Mac"]
        engine["eomarad<br/>engine, API, web app"]
        data[("eomara.db<br/>chats, files, keys")]
        models["Ollama<br/>local models"]
    end
    vpn["Private network<br/>such as Tailscale"]
    apns["Apple Push<br/>optional, no content"]
    cloud["Claude, OpenAI, Gemini<br/>only when you choose them"]

    owner --> ios & android & mac2
    ios & android & mac2 -->|"https at home"| engine
    ios & android & mac2 -.->|"away from home"| vpn -.-> engine
    engine --> data
    engine --> models
    engine -.-> cloud
    engine -.->|"something waits"| apns -.-> ios
```

There is no server of ours in this picture. The phone talks to your Mac and to nothing else, except Apple Push when you switch it on.

### HLD-2. The parts of the app

```mermaid
flowchart TB
    subgraph app["apps/mobile on the device"]
        direction TB
        subgraph native["Native screens"]
            pair["Pairing and scanner"]
            lock["App lock"]
            offline["Mac not reachable"]
            settings["Computers and settings"]
        end
        subgraph shell["Web shell"]
            web["Web view<br/>WKWebView or WebView"]
            bridge["Bridge<br/>a few checked messages"]
        end
        subgraph services["Services"]
            trust["TrustStore<br/>authority of each Mac"]
            session["SessionKeeper<br/>device key and cookie"]
            api["ApiClient<br/>native requests"]
            alerts["Alerts<br/>push or live connection"]
        end
        subgraph ext["Extensions"]
            share["Share"]
            notif["Notification text<br/>Apple only"]
        end
        keys[("Keychain or Keystore<br/>secure chip")]
    end
    engine["eomarad on the Mac"]

    pair --> trust & session
    lock --> web
    web <--> bridge
    bridge --> api & session
    web -->|"asks: is this my Mac?"| trust
    api --> trust
    session --> keys
    trust --> keys
    share --> api
    notif --> api
    alerts --> api
    web -->|"page, API, live replies"| engine
    api -->|"pairing, session, shares, alerts"| engine
```

| Part | Task | It never |
|---|---|---|
| `TrustStore` | Keeps the authority, names and addresses of each paired Mac. Judges every TLS connection | accepts a certificate because you pressed a button |
| `SessionKeeper` | Signs challenges, receives the cookie, puts it into the web view | shows the cookie to JavaScript |
| `ApiClient` | The few native requests | sends anything before the Mac is verified |
| Web shell | Shows `/app/`. Other sites open in the browser | shows another origin inside the app |
| Bridge | Files, haptics, badge, confirmation with Face ID | offers a general "run this" message |
| `Alerts` | Turns notes of the engine into notifications | puts text of an answer into one |

### HLD-3. Which technology, and why

| Option | One code base | Private authority without a profile | Reuses the 40 screens | Work to keep up |
|---|---|---|---|---|
| **A. Native shell and the web app from the Mac** | Screens yes, shell twice | **Yes, proved on iOS** | **All** | **Low** |
| B. Home Screen web app (exists) | Yes | No | All | None |
| C. Tauri mobile, as in the desktop app | Yes | I found no documented hook for it | All | Medium |
| D. Capacitor or React Native | Mostly | With own native code | All, or none | Medium |
| E. Flutter or fully native screens | Flutter yes | Yes | None | Very high |

**Decision: A.** Three reasons:

1. **You install by hand.** When the screens come from the Mac, `./start.sh` updates every phone at once. With C, D or E as a bundle, each change of a screen would need a new install on each device.
2. **The hard part is native anyway.** Trust, keys, notifications and sharing need Swift and Kotlin in every option.
3. **The engine and the screens always fit together**, because both come from the same version.

What it costs: the shell is written twice, and it must stay small. A screen moves to native code only when the web version is clearly not good enough on a phone.

**The web app on the Home Screen stays.** It needs no install and is the way in when an iPhone app has expired.

### HLD-4. Ways to the Mac

```mermaid
flowchart LR
    phone["App on the phone"]
    subgraph home["At home, same Wi-Fi"]
        lan["https://name.local:5343<br/>private authority"]
    end
    subgraph away["Away"]
        ts["Private network<br/>https://name.tailnet.ts.net:5343<br/>same authority"]
        cf["Cloudflare Tunnel<br/>https://chat.example.com<br/>public certificate"]
    end
    subgraph mac["Mac"]
        l5343["Port 5343, https<br/>marked as remote"]
        l5310["Port 5310, only this computer"]
        engine["Engine"]
    end
    phone --> lan --> l5343
    phone -.-> ts -.-> l5343
    phone -.-> cf -.-> l5310
    l5343 --> engine
    l5310 --> engine
```

| Way | Who can read the traffic | Status in this design |
|---|---|---|
| Own Wi-Fi | Only your devices | First version |
| Private network | Only your devices. The provider sees which devices talk | **Recommended away from home.** Phase 2 |
| Cloudflare Tunnel | Cloudflare too | Web app only at first. The sign-in page of Access stands in front, and native requests cannot pass it without extra work |

The private network needs no new code in the engine: the name goes into `EOMARA_HOSTS`, and port 5343 already listens on every network of the Mac. The app checks the certificate against the `.local` name in it, although it called another name. On iOS, `ts.net` needs an entry under `NSExceptionDomains`. That entry relaxes the system check for this one domain, and the stricter check of the app takes its place.

### HLD-5. Trust zones

```mermaid
flowchart TB
    subgraph z1["Zone 1: secure chip of the phone"]
        k1["Session key<br/>after first unlock"]
        k2["Confirm key<br/>Face ID or fingerprint each time"]
    end
    subgraph z2["Zone 2: app"]
        nat["Native code"]
        ck["Session cookie, not readable by JavaScript"]
    end
    subgraph z3["Zone 3: web page"]
        js["Web app from the Mac"]
        md["Text of models, always escaped"]
        frame["Diagrams in a closed frame"]
    end
    subgraph z4["Zone 4: network"]
        wifi["Wi-Fi, untrusted"]
    end
    subgraph z5["Zone 5: Mac, remote part"]
        chk["Host, origin and session checks"]
        u["User: normal work"]
    end
    subgraph z6["Zone 6: Mac, only at the computer"]
        here["Here: programs, terminal, Pilot, GitHub"]
    end
    k1 & k2 -->|"signatures only"| nat
    nat --> ck --> js
    js -->|"bridge, main page only"| nat
    md --- js
    frame -. "no bridge, no network" .- js
    js --> wifi --> chk --> u
    u -. "always refused" .-x here
```

The picture shows the state after the repair of section 7.1, which is in the engine now.

### HLD-6. Data

```mermaid
erDiagram
    users ||--o{ devices : "has"
    users ||--o{ sessions : "has"
    devices ||--o{ sessions : "renews"
    users ||--o{ notifications : "has"
    devices ||--o| push_targets : "may have"
    users ||--o{ media_jobs : "has"
    devices {
        text id PK
        text user_id FK
        text name
        text platform
        blob session_key
        blob confirm_key
        text app_version
        text created_at
        text seen_at
    }
    sessions {
        text token_hash PK
        text user_id FK
        text device_id FK "new, empty for browsers"
        text expires_at
        text reauth_until
    }
    push_targets {
        text device_id PK
        text token_box "encrypted"
        text environment
        text failed_at
    }
    media_jobs {
        text id PK
        text user_id FK
        text state
        text result_ids
        text created_at
    }
```

`devices`, `push_targets`, `media_jobs` and `sessions.device_id` are new. They come as new steps in `MIGRATIONS`, after `schema_11.sql`.

| On the phone | Where | Protection |
|---|---|---|
| Two private keys | Secure Enclave, or StrongBox or TEE | Cannot be exported |
| Authority, names, device id | Keychain, or encrypted app storage | This device only, not in a backup |
| Session cookie | Keychain and the store of the web view | This device only |
| Shares that wait for the Mac | App Group container, or app storage | File protection, at most 24 hours, at most 100 MB |
| Chats, files, answers | **Not stored** | |

## 5. Low-level design

### LLD-1. Pair with a QR code

The QR code carries the fingerprint of the authority. The phone therefore knows whom it talks to **before** it sends the code.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant MacUI as Web app on the Mac
    participant Engine as eomarad
    participant App as Mobile app
    participant Chip as Secure chip

    You->>MacUI: Security, Pair a phone
    MacUI->>Engine: POST /api/auth/pair (only at this computer)
    Engine->>Engine: Code for 5 minutes, store only its hash
    Engine-->>MacUI: code, link, QR rows, fingerprint
    MacUI-->>You: QR code
    You->>App: Scan
    App->>App: Read version, addresses, code, fingerprint
    App->>App: Ask for the Local Network permission
    App->>Engine: GET /api/auth/pair/ca, over TLS that is not trusted yet
    Note over App,Engine: Nothing secret is sent on this connection
    Engine-->>App: Certificate of the authority
    App->>App: SHA-256 equal to the fingerprint?
    alt It differs
        App-->>You: This is not your Mac. Stop
    else It is equal
        App->>Chip: Make session key and confirm key
        Chip-->>App: Two public keys
        App->>Engine: New connection, verified with that authority
        App->>Engine: POST /api/auth/pair/redeem (code, name, public keys)
        Engine->>Engine: Use the code up, store the device, open a session
        Engine-->>App: Session cookie, device id
        App->>App: Keep authority and device id, put the cookie into the web view
        App->>Engine: Web view opens /app/
        Engine-->>You: Your chats
        Engine-->>MacUI: Note: a new device was paired
    end
```

**Content of the QR code:**

```text
eomara:1?u=https://name.local:5343&u=https://name.tailnet.ts.net:5343&n=name.local&c=ABCD2345&f=<SHA-256 of the authority, base64url>
```

- Only the scanner inside the app reads it. The app does **not** register `eomara:` as a link, because another app could register the same one and receive the code.
- **Without a camera:** type address and code. The app then shows the fingerprint in groups, and you compare it with the Mac before the code is sent.
- `reauth_until` is **not** set at pairing. Today a new session counts as "password entered" for ten minutes.

### LLD-2. Open the app and renew the session

A session lasts 30 days and is not extended today. The device key gets a new one, so the phone does not have to come back to the Mac.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant App as Mobile app
    participant Chip as Secure chip
    participant Web as Web view
    participant Engine as eomarad

    You->>App: Open
    opt App lock is on
        App->>You: Face ID or fingerprint
    end
    App->>Engine: GET /readyz on each known address, first answer wins
    alt No answer in 6 seconds
        App-->>You: Your Mac cannot be reached, with what to check
    else An address answers
        alt Session has more than 7 days left
            App->>Web: Load /app/
        else It ends soon, or the engine said 401
            App->>Engine: POST /api/auth/device/challenge (device id)
            Engine-->>App: Ticket, 32 random bytes, valid for 5 minutes
            App->>Chip: Sign purpose, device id, Mac name and challenge
            Chip-->>App: Signature
            App->>Engine: POST /api/auth/device/session (ticket, signature)
            Engine->>Engine: Check signature, use the ticket up
            alt Device is known
                Engine-->>App: New session cookie
                App->>Web: Replace the cookie, load /app/
            else Device was removed
                Engine-->>App: 401 device_gone
                App->>App: Delete keys and cookie
                App-->>You: Pair again
            end
        end
    end
```

**What is signed**, one field on each line, so that a signature fits one purpose only:

```text
eomara-device-v1
session            (or: confirm)
<device id>
<name in the certificate>
<challenge, base64url>
```

The keys are P-256, the signature is ECDSA with SHA-256 in ASN.1. `ring` checks this kind already for passkeys. The public key is sent as 65 bytes (X9.63).

### LLD-3. Confirm a sensitive change, and remove a device

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Web as Web app
    participant App as Native part
    participant Chip as Secure chip
    participant Engine as eomarad

    You->>Web: Read a mail in the inbox
    Web->>Engine: GET /api/inbox/id
    Engine-->>Web: 403 reauth
    Web->>App: Bridge: confirm
    App->>Engine: POST /api/auth/device/challenge (purpose confirm)
    Engine-->>App: Ticket and challenge
    App->>Chip: Sign with the confirm key
    Chip->>You: Face ID or fingerprint
    You-->>Chip: OK
    Chip-->>App: Signature
    App->>Engine: POST /api/auth/device/confirm
    Engine->>Engine: Set reauth_until of this session, 10 minutes
    Engine-->>App: OK
    App-->>Web: Confirmed
    Web->>Engine: Same request again
    Engine-->>Web: The mail

    Note over You,Engine: A phone is lost
    You->>Engine: On the Mac: Account, Devices, Remove
    Engine->>Engine: Delete device, its sessions and its push target
    App->>Engine: Any request
    Engine-->>App: 401, and a renewal gives device_gone
```

**A trap:** today, "sign out the others", a new password, a password reset and removing the lock delete `sessions`. A device with a key would simply renew its session. All of these places in `auth.rs` must delete the matching `devices` too, and a test must cover each.

### LLD-4. A reply while the phone is locked

This works in the engine and the web app today. The app must only not get in the way.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Web as Web app
    participant OS as iOS or Android
    participant Engine as eomarad
    participant LLM as Model

    You->>Web: Send a question
    Web->>Engine: POST /api/branches/id/generations (Idempotency-Key)
    Engine-->>Web: 202, address of the events
    Engine->>LLM: Start
    Web->>Engine: GET events
    Engine-->>Web: snapshot, token, token
    You->>OS: Lock the phone
    OS->>Web: Suspended, the connection ends
    LLM-->>Engine: More text, kept by the engine
    You->>OS: Unlock
    OS->>Web: Goes on
    alt The page is still there
        Web->>Engine: GET events with Last-Event-ID
        Engine-->>Web: Only what is missing, then done
    else The system has ended the page
        OS->>Web: Process ended, the shell loads the last path again
        Web->>Engine: GET messages of the chat
        Engine-->>Web: Saved messages, and the reply that is still running
        Web->>Engine: GET events
        Engine-->>Web: snapshot with everything so far
    end
```

Both systems can end the web process in the background. The shell must handle `webViewWebContentProcessDidTerminate` on iOS and `onRenderProcessGone` on Android. Without the second one, the whole Android app ends.

### LLD-5. Approve a step of an agent

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Phone as Phone
    participant Web as Web app in the shell
    participant Engine as eomarad
    participant Agent as Agent on the Mac

    Agent->>Engine: Wants to change a file
    Engine->>Engine: Store the step with a digest of the exact action
    Engine->>Phone: Note: an agent waits for you
    You->>Phone: Tap the notification
    Phone->>Web: Open /app/agents
    Web->>Engine: GET /api/agent/runs/id
    Engine-->>Web: Step, difference, digest
    You->>Web: Approve
    Web->>Engine: POST approvals/step (approved, action_digest)
    alt It is still the same action
        Engine->>Agent: Go on
        Engine-->>Web: Running
    else It changed, or was answered at the Mac
        Engine-->>Web: 409 stale_approval
        Web-->>You: Look again
    end
```

**There are no Approve and Decline buttons in the notification.** You could not see the exact change there, and `SECURITY.md` promises that you do. A tap opens the difference.

### LLD-6. Notifications on Android

Without Google in between: while you allow it, the app keeps one connection to the Mac.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant App as Android app
    participant Service as Live connection
    participant Engine as eomarad

    You->>App: Switch on "Stay connected"
    App->>You: Ask for the notification permission
    App->>Service: Start as a foreground service, with a quiet permanent note
    Service->>Engine: GET /api/notifications/events (Last-Event-ID)
    Engine-->>Service: Open, a sign of life every 15 seconds
    Engine->>Engine: app.notify writes the note, then wakes the listeners
    Engine-->>Service: note (id, title, place)
    Service->>You: Notification with the title only
    You->>App: Tap
    App->>App: Open the place inside /app/
    alt The network goes away
        Service->>Service: Wait 5 seconds, then longer, up to 15 minutes
        Service->>Engine: Again when a network is there
        Engine-->>Service: Notes that were missed
    end
```

The service type is `specialUse`. Google lists no time limit for it, while `dataSync` ends after six hours a day. It costs some battery and shows a permanent note. When it is off, the app looks every 15 minutes at best.

### LLD-7. Notifications on iPhone and iPad

iOS does not allow a permanent connection. Apple Push is the only way to reach a closed app, and it needs the Apple Developer Program. The Mac talks to Apple directly.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant App as iPhone app
    participant Ext as Notification extension
    participant Apple as Apple Push
    participant Engine as eomarad

    You->>App: Switch on notifications
    App->>Apple: Register
    Apple-->>App: Token of this device
    App->>Engine: PUT /api/devices/current/push (token)
    Engine->>Engine: Store it encrypted
    Note over You,Engine: Later, the app is closed
    Engine->>Engine: app.notify writes the note
    Engine->>Apple: Fixed text, number of the note, mutable-content 1
    Note right of Engine: No title, no name, no content
    Apple->>Ext: Wake for about 30 seconds
    Ext->>Engine: GET /api/notifications/id, verified and signed in
    alt The Mac answers within 8 seconds
        Engine-->>Ext: Title
        Ext->>You: "An agent waits for your approval"
    else It cannot be reached
        Ext->>You: "Eomara AI has something for you"
    end
    You->>App: Tap
    App->>Engine: Open the place
    opt Apple says the token is gone
        Apple-->>Engine: 410
        Engine->>Engine: Delete the token
    end
```

- The signing key for Apple (`.p8`) is entered at the Mac and stored like the other keys, encrypted. It must never be in the app or in Git.
- Apple learns that your Mac sent something to your phone, and when. The switch says so, and is off at first.
- `reqwest` is built without HTTP/2 today. Apple Push requires it, so that feature has to be added, with the reason in the commit message.
- **With a free Apple account** the app shows notes only while it is open, and sometimes after a background refresh. The app says that plainly.

### LLD-8. Share something into a chat

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Other as Another app
    participant Share as Share extension or activity
    participant App as Mobile app
    participant Web as Web app
    participant Engine as eomarad

    You->>Other: Share a PDF, Eomara AI
    Other->>Share: File, text or link
    Share->>Share: Check kind and size, at most 5 files
    Share->>Engine: POST /api/files (name, data)
    alt The Mac answers
        Engine-->>Share: File id
        Share-->>You: Ready. Open Eomara AI?
        You->>App: Open
        App->>Web: Bridge event: shared (file ids, text)
        Web-->>You: New chat with the file attached, nothing sent
        You->>Web: Write the question and send
    else It does not
        Share->>Share: Keep it, protected, at most 24 hours
        Share-->>You: Saved. It is added when your Mac is there
        App->>Engine: At the next start: POST /api/files
    end
```

The request takes files as base64 with a limit of 32 MB for the whole body, so a file can have about 23 MB. An iOS extension also has little memory. Larger files are handed to the app and not encoded in the extension.

### LLD-9. Change between home and away

```mermaid
sequenceDiagram
    autonumber
    participant Net as Network of the phone
    participant App as Mobile app
    participant Trust as TrustStore
    participant Home as name.local
    participant Away as name.tailnet.ts.net

    Net->>App: Another network
    par Both at the same time
        App->>Home: GET /readyz
    and
        App->>Away: GET /readyz
    end
    Home-->>App: No answer
    Away-->>App: Certificate, issued for name.local
    App->>Trust: Is this my Mac?
    Trust->>Trust: Chain ends at the stored authority, and the name is name.local
    Trust-->>App: Yes
    Away-->>App: Ready
    App->>App: Is there unsent text in the page?
    alt The page is free
        App->>Away: Open the same path on the other address
        Note over App,Away: Another origin, so the session is renewed first (LLD-2)
    else Text is being written
        App-->>App: Offer the change as a bar, do not load over the text
    end
```

**Limit:** each address is an origin of its own. Settings that the web app keeps in `localStorage`, such as the theme, are separate for each. They should move into the settings of the account over time.

### LLD-10. Pictures and videos without the phone

Today the work stops when the connection ends, because it runs inside the answer (`media.rs`, `make`). On a phone that happens at every lock.

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Web as Web app
    participant Engine as eomarad
    participant Job as Media job
    participant Lane as Lane for models

    You->>Web: Make a video
    Web->>Engine: POST /api/videos/generations (Prefer respond-async)
    Engine->>Job: Start on its own
    Engine-->>Web: 202, job id, address of the events
    Web->>Engine: GET /api/media/jobs/id/events
    Job->>Lane: Wait for a turn
    Lane-->>Job: Turn
    Job-->>Web: Progress
    You->>Web: Lock the phone
    Job->>Job: Goes on
    Job->>Engine: Store the result as an upload
    Engine->>You: Note: your video is ready
    You->>Web: Open
    Web->>Engine: GET events with Last-Event-ID
    Engine-->>Web: The rest, and the id of the result
```

Without the `Prefer` header the answer stays as it is, so the current web app and the tests keep working. A job can be cancelled. After a restart of the engine it says so, as runs of agents do.

### LLD-11. Save a file, and other wishes of the page

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Web as Web app
    participant Bridge as Bridge
    participant Native as Native code

    You->>Web: Export
    Web->>Web: Is there a native bridge?
    alt iPhone and iPad
        Web->>Native: navigator.share, or a download that the shell takes over
        Native-->>You: Share sheet, Files, Photos
    else Android
        Web->>Bridge: saveFile start (name, type, size)
        Bridge->>Bridge: Right origin, main page, known message, size allowed?
        loop In pieces of 512 KB
            Web->>Bridge: saveFile part
        end
        Bridge->>Native: File is complete
        Native-->>You: Where should it go?
        Native-->>Web: Saved, or cancelled
    end
```

The Android web view neither shares files nor saves `blob:` addresses by itself, so this message is needed there. In the web app three places make downloads: `lib/util.ts` (`saveFile`), `features/Code.tsx` and `studio/engine/exporter.ts`. They should first become one.

### LLD-12. Build and install

```mermaid
sequenceDiagram
    autonumber
    actor You
    participant Script as apps/mobile/build.sh
    participant Tools as Xcode or Gradle
    participant Safe as Keychain of the Mac
    participant Phone as Phone

    You->>Script: build.sh android, or ios
    Script->>Script: Tests, version, clean Git state
    alt Android
        Script->>Safe: Password of the signing key
        Script->>Tools: assembleRelease
        Tools-->>Script: EomaraAI-version.apk
        Script->>Script: apksigner verify, SHA-256
        You->>Phone: Quick Share or USB
        Phone->>You: Allow installs from this source, warning
        You->>Phone: Install
    else iPhone, free account
        You->>Phone: Cable, trust this Mac, Developer Mode on
        Script->>Tools: Build and install on that phone
        Phone->>You: Trust the developer in Settings
        Note over Phone: Works for 7 days
    else iPhone, Developer Program
        Script->>Tools: archive and export for registered devices
        Tools-->>Script: EomaraAI-version.ipa
        You->>Phone: Device Hub or Apple Configurator, or TestFlight
    end
    You->>Phone: Open and scan the QR code
```

## 6. Interfaces

### 6.1 API of the engine

All changes add something. Nothing that exists changes its meaning, except the repair in 7.1.

| Method and path | Who | New? | Purpose |
|---|---|---|---|
| `POST /api/auth/pair` | At this computer | More fields | Adds `link`, `qr`, `fingerprint`, `addresses` |
| `GET /api/auth/pair/ca` | Everyone | New | The certificate of the authority. It is no secret |
| `POST /api/auth/pair/redeem` | Everyone, limited | More fields | Takes `device`: name, platform, version, two public keys |
| `POST /api/auth/device/challenge` | Everyone, limited | New | Ticket and challenge for `session` or `confirm` |
| `POST /api/auth/device/session` | Everyone, limited | New | Signature in, session cookie out |
| `POST /api/auth/device/confirm` | Session of that device | New | Sets `reauth_until` |
| `GET /api/devices`, `DELETE /api/devices/{id}` | Signed in | New | List and remove |
| `PUT`, `DELETE /api/devices/current/push` | Session of that device | New | Push token |
| `GET /api/notifications/events` | Signed in | New | Notes as Server-Sent Events |
| `GET /api/notifications/{id}` | Signed in | New | One note, for the extension |
| `GET /api/media/jobs/{id}/events`, `POST …/cancel` | Signed in | New | Media jobs |
| `GET /api/auth/status` | Everyone | More fields | Adds `engine_version` and the range of bridge versions |

- `guessing()` in `server.rs` lists what counts against the limit for each address. `device` must be added there.
- An unknown device id gets the same answer as a known one until the signature fails, so ids cannot be tried out.
- Another person's device, job or note is a 404, as everywhere.

### 6.2 The bridge between page and app

Version 1. JSON messages: `{ "v": 1, "id": "…", "type": "…", "data": {} }`. Every message gets one answer.

| From the page | Does | Limit |
|---|---|---|
| `hello` | Version, platform, what is available | |
| `confirm` | Face ID and LLD-3 | Once at a time |
| `saveFile` | LLD-11 | 200 MB, name without a path |
| `alerts.get`, `alerts.set` | Notifications on or off | |
| `badge`, `haptic`, `theme` | Small things | Fixed values |
| `computers` | Opens the native list of Macs | |

| From the app | Means |
|---|---|
| `shared` | Files or text from the share sheet |
| `navigate` | Open a path. Only paths under `/app/` |
| `resume` | The app is in front again |

**Rules:** only the main page, only the exact origin of the paired Mac, unknown messages are refused. On iOS the handler checks `frameInfo.isMainFrame` and the security origin. On Android, `addWebMessageListener` gets that one origin, and `addJavascriptInterface` is not used, because it reaches every frame. The diagram frame has no origin and gets nothing.

### 6.3 Changes in the web app

| File | Change |
|---|---|
| new `src/lib/native.ts` | The only place that knows the bridge. Without an app it does nothing |
| `features/Security.tsx` | QR code, list of devices |
| `lib/util.ts`, `features/Code.tsx`, `studio/engine/exporter.ts` | One way to save files |
| `state/alerts.ts` | In the app, banners come from the native part |
| `features/More.tsx` | No "Install this app" inside the app |
| `pwa.ts` | No service worker inside the app. iOS has none in a web view, and on Android it could fail with a private authority |
| `features/Composer.tsx` | Takes shared files |

## 7. Security

### 7.1 Closed: a paired phone without a password

`User::recent` in `auth.rs` returned OK at once when the profile had no password, wherever the request came from. A lost or stolen phone could so add and change tool servers, store provider keys, read the mailbox, set up a second step and delete the account.

**How it works now:**

1. `User` knows whether the request came from elsewhere (`far`). `Here` and `recent` use the same check, `User::here`.
2. `recent` without a password passes only at this computer. From elsewhere the answer is `403 only_here`. The confirm key (LLD-3) will be the one way to open this for the app: it sets `reauth_until`, and `recent` then has to accept that for a remote session without a password.
3. `stdio` servers are added, changed, given permissions and switched on only at this computer, for every profile, also with a password. From elsewhere they can be tested, switched off and removed.
4. Redeeming a pairing code no longer counts as entering the password.
5. Changing the email address needs `recent` too. A link for a new password goes to that address, so an open session was enough to take over an account when mail leaves the machine.

Tests in `crates/eomara-core/tests/api.rs`: `a_paired_phone_changes_nothing_sensitive_without_a_password`, `programs_become_tool_servers_only_at_this_computer`, `a_pairing_code_does_not_stand_in_for_the_password`. In the browser: `packages/ui/e2e/elsewhere.spec.ts`.

### 7.2 Threats

| Threat | Answer |
|---|---|
| Someone on the Wi-Fi poses as the Mac | The fingerprint comes over the camera, not over the network. The code is sent only after the check |
| Someone photographs the QR code | One use, 5 minutes, and a note on the Mac names the new device. Remove it there |
| Stolen phone, locked | Keys need the first unlock, and the confirm key needs you each time |
| Stolen phone, unlocked | App lock. Remove the device at the Mac. Sensitive changes need Face ID |
| Stolen cookie | It ends after 30 days and cannot be renewed without the chip |
| Text of a model tries to reach the phone | No raw HTML, strict policy for scripts, bridge without powerful messages |
| Another site inside the app | Navigation is limited to one origin. Everything else opens in the browser |
| Another app reads the shares that wait | App Group or private storage, protected, 24 hours |
| Content passes through Apple | Only a fixed text and a number |
| A changed APK | Android accepts an update only with the same signing key. Compare the SHA-256 at the first install |
| Loss of the Android signing key | No update is possible, only removing and installing again. Keep a backup outside the Mac |
| `ca.key` is copied from the Mac | It can sign only for the name of the Mac. Make a new authority and pair again |

### 7.3 A new authority

`docs/PHONE.md` describes when the Mac gets a new name and a new authority. Then every phone must pair again, and the app says why: "Your Mac has a new certificate. Scan the code again." It never offers to go on. The yearly change of the server certificate is not noticed, because the authority stays.

## 8. The app on each system

| | iPhone | iPad | Android | Second Mac |
|---|---|---|---|---|
| Code | SwiftUI | The same | Kotlin, Compose | The same as iPhone |
| Oldest system | iOS 17 | iPadOS 17 | Android 10 (API 29) | macOS 14 |
| Web view | WKWebView | WKWebView | Android System WebView | WKWebView |
| Keys | Secure Enclave | Secure Enclave | StrongBox, or TEE | Secure Enclave |
| Notifications | Apple Push | Apple Push | Live connection | Live connection while it runs |
| Special | iPhone Duo: both screens | Stage Manager, keyboard, pointer, several windows | Back gesture, foldables | Menu, shortcuts |

- **Mac:** the desktop app in `apps/desktop` stays the app for the Mac that runs the engine. The SwiftUI version is only for a second Mac without an engine. It is last in the plan, and can be left out.
- **iPad:** the web app switches its layout at 860 px, so Split View works without new screens. WKWebView on an iPad says it is a Mac. The app adds `EomaraMobile/<version> (iPad)`, and `device()` in `auth.rs` learns that name.
- **iOS 27 SDK:** the scene life cycle is required. The SwiftUI `App` type brings it.
- **Android 17:** an app that targets API 37 must ask for `ACCESS_LOCAL_NETWORK`. According to Google this covers `.local` names and the web view too. Without it, connections run into a timeout, so the app has to ask first and explain.
- **API 29 on Android**, because `SslCertificate.getX509Certificate()` came then and the check of the certificate needs it.

**Declarations for iOS:** `NSLocalNetworkUsageDescription`, `NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, `NSFaceIDUsageDescription`, `NSAllowsLocalNetworking`, and the exception for `ts.net` in phase 2.

### Folders

```text
apps/mobile/
  build.sh               build, check, name and hash the files
  contract/              bridge messages and test values for both platforms
  apple/
    Eomara.xcodeproj
    App/                 start, pairing, settings, lock
    Core/                TrustStore, SessionKeeper, ApiClient, Bridge (a Swift package)
    Share/               share extension
    Notify/              notification extension
    Tests/
  android/
    app/                 screens, web view, service, share
    core/                the same four parts
```

`contract/` holds examples of messages, signatures and certificates. The tests in Rust, Swift, Kotlin and TypeScript read the same files, so the four sides cannot drift apart. No library is planned for Apple. On Android: AndroidX (Compose, WebKit, WorkManager, Biometric), OkHttp and a scanner that works on the device.

## 9. Installing without a store

### 9.1 Android

1. Once: make a signing key with `keytool`. Its password goes into the keychain, and a copy of the key to a safe place outside this Mac.
2. `apps/mobile/build.sh android` makes `EomaraAI-<version>.apk` and prints its SHA-256.
3. Send it with Quick Share, USB or a messenger. On the phone, tap it and allow installs from that app.
4. Play Protect can warn, because it does not know the app.

**New rules of Google for developers.** Since 30 September 2026 they apply in Brazil, Indonesia, Singapore and Thailand, and the page of Google says "2027 and beyond" for the rest of the world. After that, an app of an unknown developer needs one of these:

| Way | Effort |
|---|---|
| `adb install` over USB | None. Google exempts it |
| Limited distribution account | Free, no identity document. Each device agrees once by QR code or link. The current page says up to 50 devices, a post from March 2026 said 20 |
| Advanced flow on the phone | Developer mode, a restart, **one day of waiting**, then a confirmation |

**Recommendation:** `adb` for your own phones, and a limited distribution account when others get the app too.

### 9.2 iPhone and iPad

This Mac has Xcode 27.3 but **no signing identity yet**. The first step is to sign in with your Apple account in Xcode, Settings, Accounts. Only you can do that.

| | Free account | Developer Program |
|---|---|---|
| File to share | No | `.ipa`, only for registered devices |
| Devices | 3 | 100 of each kind a year |
| Ends | After 7 days | With the profile, about a year. TestFlight: 90 days |
| Push notifications | No | Yes |
| Share extension with App Group and Keychain sharing | Yes | Yes |

**With a file for registered devices:**

1. Read the identifier (UDID) of each device in Device Hub or in Finder, and register it in the developer account.
2. `apps/mobile/build.sh ios` archives and exports the `.ipa`. Xcode calls this method **Release Testing**. A device that is added later needs a new export.
3. On the device, switch on **Settings, Privacy & Security, Developer Mode**. Apple names both Xcode and an `.ipa` from Configurator as cases for it. TestFlight does not need it.
4. Install with Device Hub or Apple Configurator.

**For someone who is not beside you**, TestFlight is the better way: up to 100 people of your team, and an update comes by itself. The build goes to Apple for that.

### 9.3 Updates

| What changed | What you do |
|---|---|
| Screens, engine, prompts | `./start.sh` on the Mac. Every phone has it at the next start |
| The shell | A new file for each device. This should be rare |
| Bridge | The page asks `hello` first and hides what an old app cannot do. If an app is too old, the page says so and still works as a web page |

`versionCode` and the build number rise with every build. The app shows its own version and that of the engine under Settings.

## 10. Implementation plan

Each phase ends with something that you can use. "Done" always includes the checks of `AGENTS.md` and a try in the real app. Size: S is one small change, M is several files, L is a part of its own.

```mermaid
flowchart LR
    P0["Phase 0<br/>Repair and proofs"] --> P1["Phase 1<br/>First app on your phones"]
    P1 --> P2["Phase 2<br/>Sharing, away from home"]
    P1 --> P3["Phase 3<br/>Notifications, media jobs"]
    P2 --> P4["Phase 4<br/>iPad, foldables, second Mac"]
    P3 --> P4
```

### Phase 0. Repair and proofs

| # | Task | Where | Size |
|---|---|---|---|
| 0.1 | Close the gap of section 7.1, with tests. **Built**, not merged yet | `auth.rs`, `mcp.rs`, `tests/api.rs` | M |
| 0.2 | Android tools: Java, Android Studio, SDK 37 | This Mac | S |
| 0.3 | **Android proof A:** does the web view load everything when the app checks the certificate in `onReceivedSslError`? Page, scripts, `fetch`, live replies, cookie, microphone, wrong authority refused | Throwaway app | M |
| 0.4 | **Android proof B:** does the web view find `name.local` on your phones? | Throwaway app | S |
| 0.5 | iPhone proof: the test of section 2.2 on a real device, with the Local Network question | Throwaway app | S |

**Decide after 0.3 and 0.4.** Google advises against `proceed()` in general, because most apps use it to accept everything. Here it would only follow a full check against the stored authority.

- **If A fails or is not reliable:** put `ca.crt` into the APK when it is built, in the network security configuration. Android supports this officially, also for the web view. The APK then works only with your Mac.
- **If B fails:** the app finds the Mac with `NsdManager`, and a small tunnel inside the app connects the web view to that address. TLS still reaches from the web view to the Mac.

**Done when:** 0.1 is merged, and both proofs have a written yes or no.

### Phase 1. First app on your phones

| # | Task | Where | Size |
|---|---|---|---|
| 1.1 | `devices`, `sessions.device_id`, challenge, session, confirm. Remove devices wherever sessions are removed | `schema_12.sql`, new `devices.rs`, `auth.rs`, `server.rs` | L |
| 1.2 | QR code, `GET /api/auth/pair/ca`, more fields for pairing | `auth.rs`, `lan.rs` | M |
| 1.3 | QR code and list of devices in the web app, `eomara pair` prints the QR code too | `Security.tsx`, `main.rs` | M |
| 1.4 | Shared examples for bridge, signature and certificates | `apps/mobile/contract` | S |
| 1.5 | Apple: TrustStore, SessionKeeper, pairing, web shell, "not reachable", app lock | `apps/mobile/apple` | L |
| 1.6 | Android: the same | `apps/mobile/android` | L |
| 1.7 | `native.ts`, one way to save files, no service worker in the app | `packages/ui` | M |
| 1.8 | `build.sh`, instructions in `docs/PHONE.md`, new rows in `SECURITY.md` | | M |

**Done when:** a new iPhone and a new Android phone are paired by QR code without a certificate profile. A reply that was started before the lock is complete after it. An approval works. A device that was removed at the Mac is out at once.

### Phase 2. Sharing and away from home

| # | Task | Size |
|---|---|---|
| 2.1 | Share extension and share activity, with the store for waiting files | M |
| 2.2 | Composer takes shared files | S |
| 2.3 | Several addresses for one Mac, change of the network (LLD-9) | M |
| 2.4 | `scripts/https.sh` offers the name of a private network and writes `EOMARA_HOSTS`. Steps in `docs/PHONE.md` | S |

**Done when:** a PDF from Files ends in a new chat, and the app works over mobile data with the private network on.

### Phase 3. Notifications and media jobs

| # | Task | Size |
|---|---|---|
| 3.1 | `GET /api/notifications/events`, `app.notify` wakes the listeners | M |
| 3.2 | Android: "Stay connected" | M |
| 3.3 | Apple Push: `push.rs`, HTTP/2 in `reqwest`, entry of the key at the Mac, extension. **Needs the Developer Program** | L |
| 3.4 | Media jobs (LLD-10) | L |

**Done when:** a locked phone reports an agent that waits, and a video is finished although the phone was locked. A recording of the request to Apple shows no title and no name.

### Phase 4. iPad, foldables, second Mac

| # | Task | Size |
|---|---|---|
| 4.1 | iPad: shortcuts, pointer, several windows | M |
| 4.2 | iPhone Duo and Android foldables: every pose, no loss of text when folding | M |
| 4.3 | Mac version for a computer without an engine, if you want it | M |
| 4.4 | Shortcuts and widgets, if you miss them | M |

### Order and dependencies

- 0.1 comes before everything. 1.1 and 1.2 come before 1.5 and 1.6. The two apps can then be built side by side.
- 3.3 is the only task that costs money. Everything else works without it.
- Phases 2 and 3 can change places.

## 11. Tests

| Level | What | How |
|---|---|---|
| Engine | Every new route: right, wrong, late, used twice, another person, removed device | `crates/eomara-core/tests` |
| Engine | Each way to sign out removes the device too | The same |
| Contract | Signatures and messages mean the same in four languages | `apps/mobile/contract` |
| App core | Trust: right authority, wrong one, expired, wrong name, only a server certificate | XCTest, JUnit |
| Web | Bridge there, not there, too old | Vitest |
| Whole way | Pair, chat, lock, go on, approve, remove | XCUITest and Espresso against the real engine with `fake-ollama.mjs` |
| By hand | Permission questions, Face ID, camera, a real network change, folding | Real devices, with a list in `docs/PHONE.md` |

**GitHub:** a new `mobile.yml` builds both apps without signing and runs the tests. No signing key and no Apple key goes to GitHub. Files for your phones are signed only on this Mac.

**Smallest set of devices:** one iPhone and one Android phone. A simulator cannot answer for the Local Network permission, Face ID hardware, battery or Quick Share.

## 12. Risks and decisions

| Risk | How likely | What then |
|---|---|---|
| Android refuses the private authority in part | Unknown until 0.3 | `ca.crt` inside the APK |
| A new iOS changes the check in the web view. There is a report about 26.4 with certificates that a local server in the app signs itself | Low. 27.3 works | Keep the test of 2.2 as an automatic one, and run it with each new Xcode. The web app remains |
| The weekly install on iOS is a nuisance | Certain with a free account | Developer Program, or the web app on the Home Screen |
| Google's rules reach your country | 2027 or later | `adb`, or the limited account |
| The Mac sleeps | Every day | The app says so. `awake.rs` keeps it awake during work. Waking it from afar is not part of this design |
| Two shells drift apart | Medium | Shared examples, small bridge, screens in the web app |

**Decided here:**

| # | Decision | Instead of |
|---|---|---|
| D1 | Native shell and web app from the Mac | Tauri mobile, Flutter, native screens |
| D2 | Authority by QR code, trusted only in the app | A profile in the system |
| D3 | Device key in the secure chip | Longer sessions |
| D4 | Private network away from home | A relay of our own |
| D5 | No content through Apple, no Google service | Normal push with text |
| D6 | No chats on the phone | Offline copy |
| D7 | No approval from the notification | Quick buttons |

**Open, and yours to decide:**

1. Do you join the Apple Developer Program? It decides between a new install each week and one each year, and about push on iPhone.
2. Is a private network such as Tailscale fine for you away from home?
3. Do you want a version for a second Mac at all?

## 13. Sources

Read on 25 December 2026. Code facts are from commit `561aa22`.

- Apple: [local network privacy, TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy), [NSAllowsLocalNetworking](https://developer.apple.com/documentation/bundleresources/information-property-list/nsapptransportsecurity/nsallowslocalnetworking), [checking a server by hand](https://developer.apple.com/documentation/foundation/performing-manual-server-trust-authentication), [Developer Mode](https://developer.apple.com/documentation/xcode/enabling-developer-mode-on-a-device), [memberships](https://developer.apple.com/support/compare-memberships/), [capabilities of each account](https://developer.apple.com/help/account/reference/supported-capabilities-ios/), [registered devices](https://developer.apple.com/documentation/xcode/distributing-apps-to-your-development-devices), [TestFlight](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/), [connection to Apple Push](https://developer.apple.com/documentation/usernotifications/establishing-a-token-based-connection-to-apns), [changing a notification](https://developer.apple.com/documentation/usernotifications/modifying-content-in-newly-delivered-notifications)
- Google: [developer verification](https://developer.android.com/developer-verification), [its questions and answers](https://developer.android.com/developer-verification/guides/faq), [limited distribution](https://developer.android.com/developer-verification/guides/limited-distribution), [local network permission](https://developer.android.com/privacy-and-security/local-network-permission), [types of foreground services](https://developer.android.com/develop/background-work/services/fgs/service-types), [their time limits](https://developer.android.com/develop/background-work/services/fgs/timeout), [SslErrorHandler](https://developer.android.com/reference/android/webkit/SslErrorHandler), [SslCertificate](https://developer.android.com/reference/android/net/http/SslCertificate)

**From general knowledge, not confirmed on a page today:** that AirDrop does not install an `.ipa`, that a profile for registered devices lasts about a year, that `adb` stays the simplest way after 2027, how Android's web view treats `blob:` downloads and `navigator.share`, and that APNs refuses HTTP/1.1. Phase 0 and 1 confirm what matters.
