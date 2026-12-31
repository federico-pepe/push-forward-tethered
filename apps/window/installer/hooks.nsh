; Tauri's installer ends the app at once, and then the lights of the Push stay on.
; So first we ask the app to end by itself. It needs 6 seconds, and 11 more if it writes a recording.
!macro PFT_LEAVE
  FindWindow $R8 "Tauri Window" "PushForward Tethered"
  ${If} $R8 <> 0
    DetailPrint "PushForward Tethered runs. It ends now"
    ; WM_CLOSE, and no wait for an answer: the app can hang
    System::Call 'user32::PostMessageW(p $R8, i 0x0010, p 0, p 0)'
    ; 80 looks, 250 ms each. After that, Tauri asks the user
    StrCpy $R9 80
    ${DoWhile} $R9 > 0
      ; add-ons that are built in have the same program name: they end with the app
      nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
      Pop $R7
      ${If} $R7 <> 0
        ${ExitDo}
      ${EndIf}
      Sleep 250
      IntOp $R9 $R9 - 1
    ${Loop}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro PFT_LEAVE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro PFT_LEAVE
!macroend
