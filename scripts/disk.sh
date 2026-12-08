#!/bin/sh
# 파일시스템별 사용량 (tmpfs / devtmpfs / overlay 제외)

df -hT -x tmpfs -x devtmpfs -x overlay -x squashfs 2>/dev/null || df -h
