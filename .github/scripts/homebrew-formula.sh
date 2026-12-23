#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat >&2 <<'EOF'
Usage: homebrew-formula.sh <bin> <version> <sha_darwin_arm64> <sha_darwin_x86_64> <sha_linux_arm64> <sha_linux_x86_64>
EOF
  exit 1
}

if [[ "$#" -ne 6 ]]; then
  usage
fi

bin="$1"
version="${2#v}"
sha_darwin_arm64="$3"
sha_darwin_x86_64="$4"
sha_linux_arm64="$5"
sha_linux_x86_64="$6"

case "$bin" in
  bazarr)
    class_name="Bazarr"
    desc="Bazarr from the terminal"
    ;;
  bazarr-mcp)
    class_name="BazarrMcp"
    desc="MCP server exposing the Bazarr API"
    ;;
  *)
    echo "Unknown binary: $bin" >&2
    exit 1
    ;;
esac

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.-]+)?$ ]]; then
  echo "Invalid version: $version" >&2
  exit 1
fi

for sha in "$sha_darwin_arm64" "$sha_darwin_x86_64" "$sha_linux_arm64" "$sha_linux_x86_64"; do
  if [[ ! "$sha" =~ ^[0-9a-f]{64}$ ]]; then
    echo "Invalid sha256: $sha" >&2
    exit 1
  fi
done

base_url="https://github.com/seferino-fernandez/bazarr-rs/releases/download/v${version}"

cat <<EOF
class ${class_name} < Formula
  desc "${desc}"
  homepage "https://github.com/seferino-fernandez/bazarr-rs"
  version "${version}"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "${base_url}/${bin}-aarch64-apple-darwin.tar.gz"
      sha256 "${sha_darwin_arm64}"
    else
      url "${base_url}/${bin}-x86_64-apple-darwin.tar.gz"
      sha256 "${sha_darwin_x86_64}"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "${base_url}/${bin}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${sha_linux_arm64}"
    else
      url "${base_url}/${bin}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "${sha_linux_x86_64}"
    end
  end

  def install
    bin.install "${bin}"
    generate_completions_from_executable(bin/"${bin}", "completions")
    system bin/"${bin}", "man", buildpath/"man"
    man1.install Dir[buildpath/"man/*.1"]
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/${bin} --version")
  end
end
EOF
