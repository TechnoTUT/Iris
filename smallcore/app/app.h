#include <kernel.h>

#define RUST_TASK_PRIORITY 10
#define RUST_TASK_STACK 8192

#ifndef TOPPERS_MACRO_ONLY
extern void rust_task(EXINF exinf);
#endif
