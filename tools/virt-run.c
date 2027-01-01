// Optional test harness. Only the UART data register is observed. No board
// firmware, interrupt controller, devices or host I/O are exposed to the image.
#include <stdio.h>
#include <unicorn/unicorn.h>

#define RAM   0x40000000ULL
#define ENTRY 0x40080000ULL
#define UART  0x09000000ULL
#define CHECK(cmd) do { \
    uc_err error = (cmd); \
    if (error != UC_ERR_OK) { \
        fprintf(stderr, "%s\n", uc_strerror(error)); \
        return 1; \
    } \
} while (0)

static void write_uart(uc_engine *cpu, uc_mem_type type, uint64_t address,
                       int size, int64_t value, void *data) {
    putchar((unsigned char)value);
}

static void halt(uc_engine *cpu, uint64_t pc, uint32_t size, void *done) {
    unsigned char word[4];
    if (!uc_mem_read(cpu, pc, word, sizeof word) &&
        word[0] == 0x5f && word[1] == 0x20 && word[2] == 0x03 && word[3] == 0xd5) {
        *(int *)done = 1; // WFE
        uc_emu_stop(cpu);
    }
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    FILE *file = fopen(argv[1], "rb");
    if (!file) return 2;
    static unsigned char bytes[4 * 1024 * 1024];
    size_t len = fread(bytes, 1, sizeof bytes, file);
    if (ferror(file) || !len || fgetc(file) != EOF) return 2;
    fclose(file);
    uc_engine *cpu;
    uc_hook io, code;
    int done = 0;
    CHECK(uc_open(UC_ARCH_ARM64, UC_MODE_ARM, &cpu));
    CHECK(uc_mem_map(cpu, RAM, 8 * 1024 * 1024, UC_PROT_ALL));
    CHECK(uc_mem_map(cpu, UART, 4096, UC_PROT_READ | UC_PROT_WRITE));
    CHECK(uc_mem_write(cpu, ENTRY, bytes, len));
    CHECK(uc_hook_add(cpu, &io, UC_HOOK_MEM_WRITE, write_uart, NULL, UART, UART));
    CHECK(uc_hook_add(cpu, &code, UC_HOOK_CODE, halt, &done, 1, 0));
    CHECK(uc_emu_start(cpu, ENTRY, 0, 0, 1000000));
    CHECK(uc_close(cpu));
    return !done;
}
