.PHONY: all cadical cryptominisat kahypar abc e-syn clean clean-abc clean-e-syn clean-thirdparty

JOBS ?= $(shell nproc)

ABC_DIR  := abc
ESYN_DIR := E-Syn-2-SA

# =========================================================
# KaHyPar
# =========================================================
KAHYPAR_SRC_DIR   := $(ABC_DIR)/third/kahypar-master
KAHYPAR_BUILD_DIR := $(KAHYPAR_SRC_DIR)/build
KAHYPAR_LIB_FILE  := $(KAHYPAR_BUILD_DIR)/lib/libkahypar.a

# =========================================================
# CaDiCaL (the one inside cryptominisat/)
# IMPORTANT: cryptominisat's cadiback depends on this exact path
# =========================================================
CADICAL_SRC_DIR   := $(ABC_DIR)/third/cryptominisat/cadical
CADICAL_BUILD_DIR := $(CADICAL_SRC_DIR)/build
CADICAL_LIB_FILE  := $(CADICAL_BUILD_DIR)/libcadical.a

# =========================================================
# CryptoMiniSat
# =========================================================
CMSAT_SRC_DIR        := $(ABC_DIR)/third/cryptominisat
CMSAT_BUILD_DIR      := $(CMSAT_SRC_DIR)/build

CMSAT_LIB_FILE       := $(CMSAT_BUILD_DIR)/lib/libcryptominisat5.a
CMSAT_CADIBACK_FILE  := $(CMSAT_BUILD_DIR)/cadiback/libcadiback_static.a

# This is what abc/Makefile currently links against
CMSAT_CADICAL_FILE   := $(CMSAT_BUILD_DIR)/cadical_install/libcadical.a

# =========================================================
# ABC / E-Syn
# =========================================================
ABC_BIN := $(ABC_DIR)/abc

all: abc e-syn

# =========================================================
# KaHyPar
# =========================================================
$(KAHYPAR_BUILD_DIR)/CMakeCache.txt:
	@echo "Configuring KaHyPar..."
	@mkdir -p $(KAHYPAR_BUILD_DIR)
	cmake -S $(KAHYPAR_SRC_DIR) -B $(KAHYPAR_BUILD_DIR) \
		-DCMAKE_BUILD_TYPE=Release \
		-DBUILD_TESTING=OFF \
		-DBUILD_SHARED_LIBS=OFF \
		-DKAHYPAR_PYTHON_INTERFACE=OFF

$(KAHYPAR_LIB_FILE): $(KAHYPAR_BUILD_DIR)/CMakeCache.txt
	@echo "Building KaHyPar..."
	cmake --build $(KAHYPAR_BUILD_DIR) --parallel $(JOBS)
	@test -f $(KAHYPAR_LIB_FILE)

kahypar: $(KAHYPAR_LIB_FILE)

# =========================================================
# CaDiCaL
# =========================================================
$(CADICAL_BUILD_DIR)/makefile:
	@echo "Configuring CaDiCaL..."
	@mkdir -p $(CADICAL_BUILD_DIR)
	cd $(CADICAL_SRC_DIR) && ./configure

$(CADICAL_LIB_FILE): $(CADICAL_BUILD_DIR)/makefile
	@echo "Building CaDiCaL..."
	$(MAKE) -C $(CADICAL_BUILD_DIR) -j$(JOBS)
	@test -f $(CADICAL_LIB_FILE)

cadical: $(CADICAL_LIB_FILE)

# =========================================================
# CryptoMiniSat
# Important: cadical must exist first, otherwise cadiback build breaks
# =========================================================
$(CMSAT_BUILD_DIR)/CMakeCache.txt: $(CADICAL_LIB_FILE)
	@echo "Configuring CryptoMiniSat..."
	@mkdir -p $(CMSAT_BUILD_DIR)
	cmake -S $(CMSAT_SRC_DIR) -B $(CMSAT_BUILD_DIR) \
		-DCMAKE_BUILD_TYPE=Release \
		-DBUILD_SHARED_LIBS=OFF

$(CMSAT_LIB_FILE): $(CMSAT_BUILD_DIR)/CMakeCache.txt $(CADICAL_LIB_FILE)
	@echo "Building CryptoMiniSat..."
	cmake --build $(CMSAT_BUILD_DIR) --parallel $(JOBS)
	@test -f $(CMSAT_LIB_FILE)

$(CMSAT_CADIBACK_FILE): $(CMSAT_LIB_FILE)
	@test -f $(CMSAT_CADIBACK_FILE)

# Some local cryptominisat builds may not materialize cadical_install automatically.
# Keep abc happy by syncing the cadical archive to the path abc/Makefile expects.
$(CMSAT_CADICAL_FILE): $(CADICAL_LIB_FILE)
	@echo "Syncing CaDiCaL archive for ABC..."
	@mkdir -p $(dir $(CMSAT_CADICAL_FILE))
	cp -f $(CADICAL_LIB_FILE) $(CMSAT_CADICAL_FILE)
	@test -f $(CMSAT_CADICAL_FILE)

cryptominisat: $(CMSAT_LIB_FILE) $(CMSAT_CADIBACK_FILE) $(CMSAT_CADICAL_FILE)

# =========================================================
# ABC
# =========================================================
$(ABC_BIN): $(KAHYPAR_LIB_FILE) $(CMSAT_LIB_FILE) $(CMSAT_CADIBACK_FILE) $(CMSAT_CADICAL_FILE)
	@echo "Building ABC..."
	$(MAKE) -C $(ABC_DIR) -j$(JOBS)
	@test -f $(ABC_BIN)

abc: $(ABC_BIN)

# =========================================================
# E-Syn
# =========================================================
e-syn: $(ABC_BIN)
	@echo "Building E-Syn-2-SA..."
	$(MAKE) -C $(ESYN_DIR) -j$(JOBS)

# =========================================================
# Clean
# =========================================================
clean: clean-abc clean-e-syn clean-thirdparty

clean-abc:
	@echo "Cleaning ABC..."
	-$(MAKE) -C $(ABC_DIR) clean

clean-e-syn:
	@echo "Cleaning E-Syn-2-SA..."
	-$(MAKE) -C $(ESYN_DIR) clean

clean-thirdparty:
	@echo "Cleaning KaHyPar..."
	rm -rf $(KAHYPAR_BUILD_DIR)
	@echo "Cleaning CryptoMiniSat..."
	rm -rf $(CMSAT_BUILD_DIR)
	@echo "Cleaning CaDiCaL..."
	rm -rf $(CADICAL_BUILD_DIR)