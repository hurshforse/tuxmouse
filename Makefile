# TuxMouse build / install.  Usage:
#   make                      # release build
#   sudo make install         # install to /usr/local
#   make install DESTDIR=pkg PREFIX=/usr
#   make udev-reload          # reload udev rules after install (needs root)

APPID      ?= io.github.tuxmouse.TuxMouse
PREFIX     ?= /usr/local
BINDIR     ?= $(PREFIX)/bin
DATADIR    ?= $(PREFIX)/share
UDEVDIR    ?= $(PREFIX)/lib/udev/rules.d
DOCDIR     ?= $(DATADIR)/doc/tuxmouse
LICENSEDIR ?= $(DATADIR)/licenses/tuxmouse
CARGO      ?= cargo
TARGET_DIR ?= target
CARGO_FLAGS ?=
ifneq ($(wildcard Cargo.lock),)
CARGO_FLAGS += --locked
endif

INSTALL      ?= install
INSTALL_BIN  = $(INSTALL) -Dm755
INSTALL_DATA = $(INSTALL) -Dm644

ICON_SIZES = 16 22 24 32 48 64 128 256 512
DOC_FILES  = $(wildcard README.md CHANGELOG.md docs/*.md) $(wildcard docs/re/*.md)

.PHONY: all build install uninstall udev-reload check-data clean

all: build

build:
	$(CARGO) build --release $(CARGO_FLAGS)

check-data:
	desktop-file-validate data/$(APPID).desktop
	appstreamcli validate --no-net data/$(APPID).metainfo.xml

install:
	@test -x $(TARGET_DIR)/release/tuxmouse -a -x $(TARGET_DIR)/release/tuxmousectl || \
		{ echo "error: run 'make build' first" >&2; exit 1; }
	$(INSTALL_BIN) $(TARGET_DIR)/release/tuxmouse    $(DESTDIR)$(BINDIR)/tuxmouse
	$(INSTALL_BIN) $(TARGET_DIR)/release/tuxmousectl $(DESTDIR)$(BINDIR)/tuxmousectl
	$(INSTALL_DATA) data/$(APPID).desktop      $(DESTDIR)$(DATADIR)/applications/$(APPID).desktop
	$(INSTALL_DATA) data/$(APPID).metainfo.xml $(DESTDIR)$(DATADIR)/metainfo/$(APPID).metainfo.xml
	for s in $(ICON_SIZES); do \
		$(INSTALL_DATA) data/icons/hicolor/$${s}x$${s}/apps/$(APPID).png \
			$(DESTDIR)$(DATADIR)/icons/hicolor/$${s}x$${s}/apps/$(APPID).png; \
	done
	$(INSTALL_DATA) data/icons/hicolor/scalable/apps/$(APPID).svg \
		$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/$(APPID).svg
	$(INSTALL_DATA) data/icons/hicolor/symbolic/apps/$(APPID)-symbolic.svg \
		$(DESTDIR)$(DATADIR)/icons/hicolor/symbolic/apps/$(APPID)-symbolic.svg
	$(INSTALL_DATA) data/udev/70-tuxmouse.rules $(DESTDIR)$(UDEVDIR)/70-tuxmouse.rules
	for f in $(DOC_FILES); do $(INSTALL_DATA) $$f $(DESTDIR)$(DOCDIR)/$$(basename $$f); done
	@if [ -f LICENSE ]; then $(INSTALL_DATA) LICENSE $(DESTDIR)$(LICENSEDIR)/LICENSE; fi
	@echo "Installed. Run 'make udev-reload' (as root) or replug the mouse to apply the udev rule."

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/tuxmouse $(DESTDIR)$(BINDIR)/tuxmousectl
	rm -f $(DESTDIR)$(DATADIR)/applications/$(APPID).desktop
	rm -f $(DESTDIR)$(DATADIR)/metainfo/$(APPID).metainfo.xml
	for s in $(ICON_SIZES); do \
		rm -f $(DESTDIR)$(DATADIR)/icons/hicolor/$${s}x$${s}/apps/$(APPID).png; \
	done
	rm -f $(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/$(APPID).svg
	rm -f $(DESTDIR)$(DATADIR)/icons/hicolor/symbolic/apps/$(APPID)-symbolic.svg
	rm -f $(DESTDIR)$(UDEVDIR)/70-tuxmouse.rules
	for f in $(DOC_FILES); do rm -f $(DESTDIR)$(DOCDIR)/$$(basename $$f); done
	rm -f $(DESTDIR)$(LICENSEDIR)/LICENSE
	-rmdir $(DESTDIR)$(DOCDIR) $(DESTDIR)$(LICENSEDIR) 2>/dev/null

udev-reload:
	udevadm control --reload
	udevadm trigger --subsystem-match=hidraw --action=change

clean:
	$(CARGO) clean
