# ARA 779 — Migrações Seguras
.PHONY: build test demo planejar serve grafico assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara779 demo

planejar: build
	./bin/ara779 planejar exemplo/migracao.json || test $$? -eq 2

serve: build
	./bin/ara779 serve

grafico: build
	./bin/ara779 grafico assets/grafico.svg

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara779 grafico /tmp/grafico-779.svg
	diff assets/grafico.svg /tmp/grafico-779.svg
	./bin/ara779 demo > /dev/null

clean:
	cargo clean
