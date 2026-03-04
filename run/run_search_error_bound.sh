#!/bin/bash
set -euo pipefail

# ============================================================================
# run_search_error_bound.sh
#   输入：ori.blif、als.blif、work_dir
#   功能：最大汉明距离/最大误差距离搜索 + 合并反例 + VECBEE 仿真
#
# 依赖：
#   - abc 在 PATH
#   - docker (可选：若要跑 VECBEE)
#   - utils.sh 内包含 find_max_hd / find_max_ed
#
# 用法：
#   ./run_search_error_bound.sh <ori.blif> <als.blif> <work_dir> [po_config] [max_error_dist] [vecbee_samples] [docker_container] [calc_bin]
#
# 示例：
#   ./run_search_error_bound.sh ./ori.blif ./als.blif ./work \
#       ./adder.after_shortnames.poconfig 0xFFFF 100000 als_min_container \
#       /data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics
# ============================================================================

# --------- 修改为你自己的 utils.sh 路径（默认与原脚本一致） ----------
UTILS_SH_DEFAULT="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh"
source "${UTILS_SH_DEFAULT}"

# ---------------------------- args ----------------------------
if [[ $# -lt 3 ]]; then
  echo "Usage: $0 <ori.blif> <als.blif> <work_dir> [po_config] [max_error_dist] [vecbee_samples] [docker_container] [calc_bin]" >&2
  exit 2
fi

ORI_BLIF="$1"
ALS_BLIF="$2"
WORK_DIR="$3"

PO_CONFIG="${4:-}"                 # 可选：如果你仍想用 config；为空则走“valid PO 字典序权重”fallback（需你已改 ABC 代码）
MAX_ERROR_DIST="${5:-0x3750280}"      # ED 搜索上界（hex/dec）
VECBEE_SAMPLES="${6:-100000}"
DOCKER_CONTAINER="${7:-als_min_container}"
CALC_BIN="${8:-/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics}"

mkdir -p "${WORK_DIR}"

# ---------------------------- run ----------------------------
echo "[run_search_error_bound] ORI_BLIF = ${ORI_BLIF}"
echo "[run_search_error_bound] ALS_BLIF = ${ALS_BLIF}"
echo "[run_search_error_bound] WORK_DIR = ${WORK_DIR}"
echo "[run_search_error_bound] PO_CONFIG = ${PO_CONFIG:-"(empty => fallback weights)"}"
echo "[run_search_error_bound] MAX_ERROR_DIST = ${MAX_ERROR_DIST}"

run_hd_ed_search_and_sim \
  "${ORI_BLIF}" \
  "${ALS_BLIF}" \
  "${PO_CONFIG:-}" \
  "${WORK_DIR}" \
  "${MAX_ERROR_DIST}" \
  "${VECBEE_SAMPLES}" \
  "${DOCKER_CONTAINER}" \
  "${CALC_BIN}"
