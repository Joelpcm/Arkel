#!/bin/bash
# Stands in for SteamCMD: prints what it prints and leaves a tiny "game".
# The build it offers can be changed with /ark/server/fake-build.
build=$(cat /ark/server/fake-build 2>/dev/null || echo 27643206)
case "$*" in
  *app_info_print*)
    printf '"2430930"\n{\n"branches"\n{\n"public"\n{\n"buildid" "%s"\n}\n}\n}\n' "$build" ;;
  *app_update*)
    dir=/ark/server
    for p in 3.21 28.40 55.02 81.77 99.10; do
      echo " Update state (0x61) downloading, progress: $p (1 / 9)"; sleep "${FAKE_STEP_SECONDS:-1}"
    done
    for p in 40.00 90.00; do
      echo " Update state (0x5) verifying install, progress: $p (1 / 9)"; sleep "${FAKE_STEP_SECONDS:-1}"
    done
    mkdir -p $dir/steamapps $dir/ShooterGame/Binaries/Win64
    echo fake > $dir/ShooterGame/Binaries/Win64/ArkAscendedServer.exe
    printf '"AppState"\n{\n\t"appid"\t\t"2430930"\n\t"StateFlags"\t\t"4"\n\t"buildid"\t\t"%s"\n}\n' "$build" \
      > $dir/steamapps/appmanifest_2430930.acf
    echo "Success! App '2430930' fully installed." ;;
esac
