; Use the installer's existing explicit Remove app data checkbox.
; Updates, silent uninstalls, and an unchecked box must preserve history.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    ${If} $LOCALAPPDATA != ""
      RMDir /r "$LOCALAPPDATA\ClipFlow"
    ${EndIf}
  ${EndIf}
!macroend
