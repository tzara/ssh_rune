#!/bin/bash
#/service/swarm/ags/admin/cluster_status.sh
set -euo pipefail

#ENV_TYPE=dev
#SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SCRIPT_DIR="/service/swarm/ags/admin/"
source "${SCRIPT_DIR}/common/mode.env"
source "${SCRIPT_DIR}/common/pg_common.sh"

#SERVICE_NAME="ags-${ENV_TYPE}-db_pg-0"

echo "========== REPMGR CLUSTER =========="
echo

show_repmgr_cluster "$SVC_PG0"

echo
echo "========== REPMGR SERVICE =========="
echo

show_repmgr_service_status "$SVC_PG0"