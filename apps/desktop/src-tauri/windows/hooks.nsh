; Extra steps for the NSIS installer (tauri.conf.json: bundle.windows.nsis.installerHooks).

; Remove FDownly's registration with the browsers, which lets the extension pair
; without a code (src/native_host.rs). Not when an update replaces this copy:
; the new one keeps using it. The program is still there at this point.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --unregister-browsers'
  ${EndIf}
!macroend
