.PHONY: all abc e-syn clean

all: abc e-syn

abc:
	@echo "Building abc..."
	$(MAKE) -C abc -j32

e-syn:
	@echo "Building E-Syn-2-SA..."
	$(MAKE) -C E-Syn-2-SA

clean:
	@echo "Cleaning abc..."
	$(MAKE) -C abc clean
	@echo "Cleaning E-Syn-2-SA..."
	$(MAKE) -C E-Syn-2-SA clean
