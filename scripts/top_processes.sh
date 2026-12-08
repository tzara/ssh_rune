#!/bin/sh
# CPU 사용률 상위 15개 프로세스 (procps 의 ps 가 아니면 ps aux 로 대신한다)

if ps -eo pid,user,%cpu,%mem,etime,comm --sort=-%cpu >/dev/null 2>&1; then
    ps -eo pid,user,%cpu,%mem,etime,comm --sort=-%cpu | head -n 16
else
    ps aux | head -n 16
fi
