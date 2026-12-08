#!/bin/sh
# 호스트명, OS, 커널, 가동 시간, CPU, 메모리

echo "== host"
hostname
echo
echo "== os"
if [ -r /etc/os-release ]; then
    . /etc/os-release
    echo "${PRETTY_NAME:-$NAME $VERSION}"
else
    uname -s
fi
echo
echo "== kernel"
uname -r
echo
echo "== uptime"
uptime
echo
echo "== cpu"
echo "cores: $(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN)"
grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2- | sed 's/^ *//'
echo
echo "== memory"
free -h 2>/dev/null || grep -E '^(MemTotal|MemAvailable|SwapTotal|SwapFree):' /proc/meminfo
