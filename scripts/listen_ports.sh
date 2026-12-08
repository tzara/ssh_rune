#!/bin/sh
# LISTEN 중인 TCP 포트와 프로세스.
# 다른 사용자의 프로세스 이름은 root 권한이 있어야 보인다: 비밀번호 없는 sudo 가 되면 그걸 쓴다.

run() {
    if sudo -n true 2>/dev/null; then sudo -n "$@"; else "$@"; fi
}

if command -v ss >/dev/null 2>&1; then
    run ss -ltnp
elif command -v netstat >/dev/null 2>&1; then
    run netstat -ltnp
else
    echo "neither ss nor netstat is installed" >&2
    exit 1
fi
