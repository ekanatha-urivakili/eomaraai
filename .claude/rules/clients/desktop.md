---
paths:
  - "apps/desktop/**"
  - ".github/workflows/installers.yml"
---

# Desktop app and installers

- The window has no access to the system. Do not add Tauri commands or permissions for the web page.
- Updates start only by a press of the owner at this computer. Keep the checks for version, size, SHA-256 and signature.
- Shell scripts run in Git Bash on Windows too. Test both `try-mac.sh` and `try-windows.ps1` paths, or say which one was not tried.
- GitHub Actions are pinned to a commit with the version as a comment. Keep that, `persist-credentials: false` and read-only permissions.
- The file names of the installers are what older apps look for. Changing them breaks updates.
