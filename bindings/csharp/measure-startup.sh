#!/bin/sh
# Measures process start-up of an empty .NET 8 console app, so the claim "the
# .NET layer is not in the path of a Luna Script program" rests on a number
# rather than on an opinion. Companion to spike S5, which measured the same
# thing for Rust and C.
#
# Requires the .NET SDK. Writes spikes/results/s5-dotnet.txt.
set -eu
cd "$(dirname "$0")"
root=$(cd ../.. && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/app"
cat > "$work/app/app.csproj" <<'EOF'
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <TargetFramework>net8.0</TargetFramework>
    <AssemblyName>app</AssemblyName>
  </PropertyGroup>
</Project>
EOF
printf 'internal static class P { private static void Main() { } }\n' > "$work/app/Program.cs"
dotnet build "$work/app/app.csproj" -c Release -v q --nologo > /dev/null
exe="$work/app/bin/Release/net8.0/app"

{
  echo "# S5 addendum: .NET process start-up"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "dotnet: $(dotnet --version)"
  echo "note: 40 spawns of an empty .NET 8 console app, wall clock, same host as S5"
  echo
  echo "## Raw output"
  samples="$work/samples.txt"
  : > "$samples"
  i=0
  while [ "$i" -lt 40 ]; do
    start=$(date +%s%N)
    "$exe"
    end=$(date +%s%N)
    echo $(( (end - start) / 1000000 )) >> "$samples"
    i=$((i + 1))
  done
  sort -n "$samples" | awk '
    { v[NR] = $1 }
    END {
      min = v[1];
      median = v[int((NR + 1) / 2)];
      printf "S5D dotnet_exec runs=%d min_ms=%.1f median_ms=%.1f\n", NR, min, median
    }'
  echo
  echo "For comparison, from spikes/results/s5.txt:"
  grep -E '^S5 exec' "$root/spikes/results/s5.txt" || true
} | tee "$root/spikes/results/s5-dotnet.txt"
