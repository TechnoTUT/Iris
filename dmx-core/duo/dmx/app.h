#include <kernel.h>

#define DMX_PRIORITY 10
#define DMX_STACK    8192

#ifndef TOPPERS_MACRO_ONLY
extern void dmx_task(EXINF exinf);
#endif
