; Current-user install. Start asynchronously from the finish page.
!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_RUN_FUNCTION
  !define MUI_FINISHPAGE_RUN_FUNCTION LaunchCandidate
  !define MUI_FINISHPAGE_RUN_NOTCHECKED
  Function LaunchCandidate
    SetOutPath "$INSTDIR"
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe"'
    IfErrors 0 +2
      MessageBox MB_ICONEXCLAMATION "Abra o aplicativo pelo menu Iniciar."
  FunctionEnd
!macroend
