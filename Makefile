.PHONY: all cadical cryptominisat kahypar abc e-syn clean clean-abc clean-e-syn clean-thirdparty

JOBS ?= $(shell nproc)

ABC_DIR                := abc
CADICAL_SRC_DIR        := $(ABC_DIR)/third/cryptominisat/cadical
CADICAL_BUILD_DIR      := $(CADICAL_SRC_DIR)/build
CRYPTOMINISAT_SRC_DIR  := $(ABC_DIR)/third/cryptominisat
CRYPTOMINISAT_BUILD_DIR:= $(CRYPTOMINISAT_SRC_DIR)/build
KAHYPAR_SRC_DIR        := $(ABC_DIR)/third/kahypar-master
KAHYPAR_BUILD_DIR      := $(KAHYPAR_SRC_DIR)/build
ESYN_DIR               := E-Syn-2-SA

all: cadical cryptominisat kahypar abc e-syn

cadical:
	@echo "Building cadical..."
	@mkdir -p $(CADICAL_BUILD_DIR)
	cmake -S $(CADICAL_SRC_DIR) -B $(CADICAL_BUILD_DIR) -DCMAKE_BUILD_TYPE=Release
	$(MAKE) -C $(CADICAL_BUILD_DIR) -j$(JOBS)

kahypar:
	@echo "Building kahypar-master..."
	@mkdir -p $(KAHYPAR_BUILD_DIR)
	cmake -S $(KAHYPAR_SRC_DIR) -B $(KAHYPAR_BUILD_DIR) \
		-DCMAKE_BUILD_TYPE=Release \
		-DBUILD_TESTING=OFF \
		-DBUILD_SHARED_LIBS=OFF \
		-DKAHYPAR_PYTHON_INTERFACE=OFF
	$(MAKE) -C $(KAHYPAR_BUILD_DIR) -j$(JOBS)

cryptominisat:
	@echo "Building cryptominisat..."
	@mkdir -p $(CRYPTOMINISAT_BUILD_DIR)
	cmake -S $(CRYPTOMINISAT_SRC_DIR) -B $(CRYPTOMINISAT_BUILD_DIR) \
		-DCMAKE_BUILD_TYPE=Release \
		-DBUILD_SHARED_LIBS=OFF
	$(MAKE) -C $(CRYPTOMINISAT_BUILD_DIR) -j$(JOBS)

abc: cadical cryptominisat kahypar
	@echo "Building abc..."
	$(MAKE) -C $(ABC_DIR) -j$(JOBS)

e-syn:
	@echo "Building E-Syn-2-SA..."
	$(MAKE) -C $(ESYN_DIR)

clean: clean-abc clean-e-syn clean-thirdparty

clean-abc:
	@echo "Cleaning abc..."
	-$(MAKE) -C $(ABC_DIR) clean

clean-e-syn:
	@echo "Cleaning E-Syn-2-SA..."
	-$(MAKE) -C $(ESYN_DIR) clean

clean-thirdparty:
	@echo "Cleaning cadical..."
	rm -rf $(CADICAL_BUILD_DIR)
	@echo "Cleaning kahypar-master..."
	rm -rf $(KAHYPAR_BUILD_DIR)
	@echo "Cleaning cryptominisat..."
	rm -rf $(CRYPTOMINISAT_BUILD_DIR)