# Unsafe boundaries

**English** · [日本語](unsafeの境界.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

The initial Rust implementation permits mmio and call in restricted System contexts. Application code cannot directly use unsafe operations. Limit each region to its stated operation and rationale. Retain ownership checks. Additional permissions and trusted module access remain proposals.

## Examples from the review

```text
// 呼び出し条件は virt の UART が初期化済みで、呼び出し元が出力を占有していること。
unsafe fn uart_send(byte Byte) Bool:
	unsafe(mmio, "virt の UART の状態とデータに32ビット幅でアクセスする"):
		let data U64 = 150994944  // 0x09000000
		let flags U64 = 150994968 // 0x09000018
		let full U32 = 32
		for attempt in 1..100000:
			let status = mmio_read_u32(flags)
			if (status & full) == 0:
				mmio_write_u32(data, byte as U32)
				return true
			.
		.
	.
	return false
.

unsafe fn boot_log() Bool:
	unsafe(call, "virt の起動直後で UART 設定済み。割り込み前の単一 CPU が占有中"):
		return uart_send(65)
	.
.
```
