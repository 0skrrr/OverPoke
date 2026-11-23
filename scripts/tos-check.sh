#!/bin/sh
# Fails if the Android app could interact with Pokémon GO in a way its rules forbid.
# See docs/tos-compliance.md. Runs automatically before every Gradle build.
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APK="${1:-}"
case "$APK" in /*|"") ;; *) APK="$ROOT/$APK" ;; esac
cd "$ROOT/android/app/src/main"
fail=0
check() { # $1 = pattern, $2 = where, $3 = reason
  if grep -rInE "$1" $2 >/dev/null 2>&1; then
    echo "ToS CHECK FAILED: $3"; grep -rInE "$1" $2 | sed 's/^/   /'; fail=1
  fi
}
M=AndroidManifest.xml
# Requesting network is forbidden; removing a library's request (tools:node="remove") is required.
if grep -E 'uses-permission[^>]*android\.permission\.(INTERNET|ACCESS_NETWORK_STATE)' "$M" | grep -v 'tools:node="remove"' >/dev/null; then
  echo "ToS CHECK FAILED: network access (app must never talk to any server)"; fail=1
fi
check 'BIND_ACCESSIBILITY_SERVICE|accessibilityservice' "$M" "accessibility service (input automation)"
check 'QUERY_ALL_PACKAGES'                            "$M" "inspecting installed apps"
check 'INJECT_EVENTS|ACCESS_(FINE|COARSE|MOCK)_LOCATION' "$M" "input injection or location"
check 'dispatchGesture|injectInputEvent|Instrumentation|performAction\(|GestureDescription|AccessibilityService' "kotlin java" "input injection / automation API"
check '"input (tap|swipe|text|keyevent)"|input tap|input swipe' "kotlin java" "shell input injection"
check 'getRunningAppProcesses|/proc/[0-9]|nianticlabs|scopely' "kotlin java" "touching the game process or servers"
# Final APK (after library manifests are merged): must not request any forbidden permission.
if [ -n "$APK" ] && [ -f "$APK" ]; then
  AAPT2=$(ls -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/build-tools/*/aapt2 | sort -V | tail -1)
  PERMS=$("$AAPT2" dump permissions "$APK")
  if echo "$PERMS" | grep -E 'INTERNET|ACCESS_NETWORK_STATE|ACCESSIBILITY|QUERY_ALL_PACKAGES|LOCATION|INJECT_EVENTS' >/dev/null; then
    echo "ToS CHECK FAILED: the built APK requests forbidden permissions:"; echo "$PERMS" | sed 's/^/   /'; fail=1
  else
    echo "APK permissions OK: $(echo "$PERMS" | grep -c 'uses-permission') requested, none forbidden."
  fi
fi
[ $fail -eq 0 ] && echo "ToS check passed: read-only, offline, no input injection."
exit $fail
