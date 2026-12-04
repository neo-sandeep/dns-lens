; Clean uninstall (spec 11): remove what DNS Lens itself created outside the install folder.
; Skipped during an update, which reinstalls over the same path and keeps the user's settings.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; Start-at-login value written by Settings > Background collection (per user, no admin).
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DNS Lens"
    ; Stored history lives outside Tauri's identifier folder; remove it only when the user ticks
    ; "Delete the application data".
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$LOCALAPPDATA\DNSLens"
    ${EndIf}
  ${EndIf}
!macroend
