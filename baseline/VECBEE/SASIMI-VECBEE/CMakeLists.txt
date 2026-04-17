# Set the minimum version of CMake that can be used
cmake_minimum_required(VERSION 3.5)

# Set the project name
add_subdirectory(abc)
project (sasimi-vecbee)

# Add include paths
include_directories(${PROJECT_SOURCE_DIR}/abc/src)
include_directories(${PROJECT_SOURCE_DIR}/inc)

# Add definitions
add_definitions(-DLIN64 -g -Wall -O3 -std=c++2a)

# set output path
set(EXECUTABLE_OUTPUT_PATH ${PROJECT_SOURCE_DIR})

# -----------------------------------------------------------
# 1. 配置主程序 (Original SASIMI-VECBEE)
# -----------------------------------------------------------

# 收集 src 下的所有源文件
aux_source_directory(${PROJECT_SOURCE_DIR}/src ALL_SOURCES)

# !!! 关键步骤 !!!
# 从主程序的源文件列表中移除新写的 calc_error_metrics.cc
# 否则会出现 "multiple definition of main" 错误
list(REMOVE_ITEM ALL_SOURCES ${PROJECT_SOURCE_DIR}/src/calc_error_metrics.cc)

# 编译主程序
add_executable(sasimi-vecbee.out ${ALL_SOURCES})

# 链接库 (主程序)
target_link_libraries(sasimi-vecbee.out libabc -lm -ldl -rdynamic -lreadline -ltermcap -lpthread -lstdc++ -lrt -lstdc++fs)

# -----------------------------------------------------------
# 2. 配置新工具 (Error Metrics Calculator)
# -----------------------------------------------------------

# 手动指定新工具需要的源文件
# 注意：这里只包含它依赖的模块 (simulator, cktUtil)，不要包含 main.cc 或 sasimi.cc
set(METRICS_TOOL_SOURCES 
    ${PROJECT_SOURCE_DIR}/src/calc_error_metrics.cc
    ${PROJECT_SOURCE_DIR}/src/simulator.cc
    ${PROJECT_SOURCE_DIR}/src/cktUtil.cc
)

# 编译新工具
add_executable(calc_error_metrics ${METRICS_TOOL_SOURCES})

# 链接库 (新工具需要与主程序相同的依赖，特别是 libabc)
target_link_libraries(calc_error_metrics libabc -lm -ldl -rdynamic -lreadline -ltermcap -lpthread -lstdc++ -lrt -lstdc++fs)