# Each part runs alone:
#   make runner          runner (web UI, Jira polling, agent supervisor) on a freshly built web UI
#   make runner-nobuild  the same without the build, after pending migrations; uses public/hot if present, else public/build
#   make web-hot         web UI dev server with hot reload; it writes public/hot, which a debug runner picks up
# Desktop shell: `make desktop` in leucobryum-desktop.
.PHONY: runner runner-nobuild web-hot drop-instance

runner:
	@test ! -e public/hot || { echo "public/hot exists: 'make web-hot' is running (or died). Stop it, or remove the file."; exit 1; }
	npm run build
	$(MAKE) runner-nobuild

runner-nobuild:
	docker compose up -d --wait postgres
	cargo run -- migrate
	cargo run -- jar:start

web-hot:
	npm run dev:vite; rm -f public/hot

# Deletes the database of an instance: `make drop-instance NAME=team-a`. Its root directory stays. Stop its runner first.
drop-instance:
	@test -n "$(NAME)" || { echo "Usage: make drop-instance NAME=<instance>"; exit 1; }
	docker compose up -d --wait postgres
	cargo run -- jar:drop --instance $(NAME) --yes
