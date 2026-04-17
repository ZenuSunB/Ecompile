.PHONY: all cadical cryptominisat kahypar-master abc e-syn clean

all: cadical cryptominisat kahypar-master abc e-syn

cadical:
	@echo "Building cadical..."
	mkdir -p abc/third/cryptominisat/cadical/build
	cd abc/third/cryptominisat/cadical/build && cmake .. -DCMAKE_BUILD_TYPE=Release
	cd abc/third/cryptominisat/cadical/build && $(MAKE)

kahypar-master:
	@echo "Building kahypar-master..."
	mkdir -p abc/third/kahypar-master/build
	cd abc/third/kahypar-master/build && cmake .. -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF -DBUILD_SHARED_LIBS=OFF -DKAHYPAR_PYTHON_INTERFACE=OFF
	cd abc/third/kahypar-master/build && $(MAKE)

cryptominisat:
	@echo "Building cryptominisat..."
	mkdir -p abc/third/cryptominisat/build
	cd abc/third/cryptominisat/build && cmake .. -DCMAKE_BUILD_TYPE=Release
	cd abc/third/cryptominisat/build && $(MAKE)

abc:
	@echo "Building abc..."
	$(MAKE) -C abc

e-syn:
	@echo "Building E-Syn-2-SA..."
	$(MAKE) -C E-Syn-2-SA

clean:
	@echo "Cleaning abc..."
	$(MAKE) -C abc clean
	@echo "Cleaning E-Syn-2-SA..."
	$(MAKE) -C E-Syn-2-SA clean
	@echo "Cleaning cadical..."
	rm -rf abc/third/cryptominisat/cadical/build
	@echo "Cleaning kahypar-master..."
	rm -rf abc/third/kahypar-master/build
	@echo "Cleaning cryptominisat..."
	rm -rf abc/third/cryptominisat/build