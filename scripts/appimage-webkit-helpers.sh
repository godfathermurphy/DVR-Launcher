#!/usr/bin/env bash
set -euo pipefail

input="${1:?usage: appimage-webkit-helpers.sh <file.AppImage>}"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
tool="${APPIMAGETOOL:-appimagetool}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$input" "$work/app.AppImage"
chmod +x "$work/app.AppImage"
(cd "$work" && APPIMAGE_EXTRACT_AND_RUN=1 ./app.AppImage --appimage-extract >/dev/null)
dir="$work/squashfs-root"
lib="$dir/usr/lib"
helpers="$lib/x86_64-linux-gnu/webkit2gtk-4.1"

if [ ! -f "$lib/libwebkit2gtk-4.1.so.0" ] || [ ! -d "$helpers" ]; then
  echo "no bundled WebKitGTK and helpers in $input" >&2
  exit 1
fi

patched=()
while IFS= read -r -d '' file; do
  rel="${file#"$lib"/}"
  up="$(dirname "$rel" | awk -F/ '{ s = ""; for (i = 1; i <= NF; i++) s = s "/.."; print s }')"
  patchelf --force-rpath --set-rpath "\$ORIGIN:\$ORIGIN$up" "$file"
  echo "RPATH of usr/lib/$rel: $(patchelf --print-rpath "$file")"
  patched+=("$file")
done < <(find "$helpers" -type f \( -name 'WebKit*Process' -o -name '*.so' \) -print0)

if [ "${#patched[@]}" -lt 3 ]; then
  echo "expected WebKitWebProcess, WebKitNetworkProcess and the injected bundle; patched ${#patched[@]}" >&2
  exit 1
fi

failed=0
for file in "${patched[@]}"; do
  out="$(env -u LD_LIBRARY_PATH ldd "$file" 2>&1 || true)"
  if grep -q '=> not found' <<<"$out"; then
    echo "${file#"$dir"/} is missing libraries:" >&2
    grep '=> not found' <<<"$out" >&2
    failed=1
  fi
  while read -r name _ path _; do
    [ -n "${path:-}" ] && [ -e "$lib/$name" ] || continue
    case "$(realpath "$path")" in
      "$dir"/*) ;;
      *) echo "${file#"$dir"/} loads $name from $path instead of the AppImage" >&2; failed=1 ;;
    esac
  done < <(grep '=> /' <<<"$out")
done
[ "$failed" -eq 0 ] || exit 1
echo "WebKitGTK helpers resolve their libraries inside the AppImage"

chmod -R u+rwX,go+rX,go-w "$dir"

out="$work/out.AppImage"
ARCH="${ARCH:-x86_64}" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$dir" "$out" >/dev/null
mv -f "$out" "$input"
echo "rebuilt $input with ${#patched[@]} WebKitGTK helper(s) loading from usr/lib"
