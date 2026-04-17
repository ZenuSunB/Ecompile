.PHONY: all cadical cryptominisat kahypar abc e-syn clean

all: cadical cryptominisat kahypar abc e-syn

cadical:
    @echo "Building cadical..."
    mkdir -p abc/third/cryptominisat/cadical/build
    cd abc/third/cryptominisat/cadical/build && cmake .. -DCMAKE_BUILD_TYPE=Release
    cd abc/third/cryptominisat/cadical/build && $(MAKE)

kahypar:
    @echo "Building kahypar-master..."
    mkdir -p abc/third/kahypar-master/build
    cd abc/third/kahypar-master/build && cmake .. -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF -DBUILD_SHARED_LIBS=OFF -DKAHYPAR_PYTHON_INTERFACE=OFF
    cd abc/third/kahypar-master/build && $(MAKE)

cryptominisat:
    @echo "Building cryptominisat..."
    mkdir -p abc/third/cryptominisat/build
    cd abc/third/cryptominisat/build && cmake .. -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF
    cd abc/third/cryptominisat/build && $(MAKE)

abc: cadical cryptominisat kahypar
    @echo "Building abc..."
    cd abc && make -j64

e-syn:
    @echo "Building E-Syn-2-SA..."
    cd E-Syn-2-SA && $(MAKE)

clean:
    @echo "Cleaning abc..."
    cd abc && $(MAKE) clean
    @echo "Cleaning E-Syn-2-SA..."
    cd E-Syn-2-SA && $(MAKE) clean
    @echo "Cleaning cadical..."
    rm -rf abc/third/cryptominisat/cadical/build
    @echo "Cleaning kahypar-master..."
    rm -rf abc/third/kahypar-master/build
    @echo "Cleaning cryptominisat..."
    rm -rf abc/third/cryptominisat/build