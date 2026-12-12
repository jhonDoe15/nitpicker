async function main() {
using r = open();
void <r:x />;
}
async function two() {
using r = open();
void <a:r></a:r>;
}
async function attr() {
using r = open();
void <x a:r="1" r:y={1} />;
}
