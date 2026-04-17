# 1. 克隆仓库（包含子模块）  
git clone --recursive git@github.com:kahypar/kahypar.git  
  
# 2. 创建构建目录  
mkdir build && cd build  
  
# 3. 配置CMake（构建静态库）  
cmake .. -DCMAKE_BUILD_TYPE=RELEASE -DBUILD_SHARED_LIBS=OFF  
  
# 4. 构建并安装库  
make install.library