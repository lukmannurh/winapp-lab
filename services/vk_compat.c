/* winrun-lab Vulkan compatibility layer (MIT).
 *
 * Why: Blender 5.3.1 GUI with the Vulkan backend exits silently in
 * Wine 12.0-rc2 on lavapipe. Trace (WINEDEBUG=+vulkan, 1 Jan 2027):
 * vkGetDeviceBufferMemoryRequirementsKHR raises exception 0xc0000005
 * in the Wine unix call. That function comes from
 * VK_KHR_maintenance4. Hiding that one extension makes Blender use
 * the older vkGetBufferMemoryRequirements2 path, and the GUI then
 * runs on lavapipe (screenshot verified, backend log "Vulkan").
 *
 * This layer only filters one device extension and its two entry
 * points. It changes no rendering. Software Vulkan on CPU is still
 * not a GPU and proves no GPU timing.
 * Enable: winrun sets it for blender.exe, or WINAPP_VULKAN_COMPAT=1.
 */
#define _GNU_SOURCE
#include <string.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdio.h>
typedef void* VkHandle; typedef int VkResult;
typedef struct { char extensionName[256]; uint32_t specVersion; } VkExtensionProperties;
typedef struct { char layerName[256]; uint32_t specVersion; uint32_t implementationVersion; char description[256]; } VkLayerProperties;
typedef struct VkLayerInstanceLink { struct VkLayerInstanceLink* pNext; void* pfnNextGetInstanceProcAddr; void* pfnNextGetDeviceProcAddr; } VkLayerInstanceLink;
typedef struct VkLayerInstanceCreateInfo { uint32_t sType; const void* pNext; int function; union { VkLayerInstanceLink* pLayerInfo; } u; } VkLayerInstanceCreateInfo;
typedef struct VkLayerDeviceLink { struct VkLayerDeviceLink* pNext; void* pfnNextGetInstanceProcAddr; void* pfnNextGetDeviceProcAddr; } VkLayerDeviceLink;
typedef struct VkLayerDeviceCreateInfo { uint32_t sType; const void* pNext; int function; union { VkLayerDeviceLink* pLayerInfo; } u; } VkLayerDeviceCreateInfo;
typedef void* (*PFN_gipa)(VkHandle,const char*);
typedef void* (*PFN_gdpa)(VkHandle,const char*);
static PFN_gipa next_gipa; static PFN_gdpa next_gdpa; static VkHandle g_inst;
static const char* blocked[]={"VK_KHR_maintenance4",NULL};
static int is_blocked_ext(const char*n){for(int i=0;blocked[i];i++)if(!strcmp(n,blocked[i]))return 1;return 0;}
static int is_blocked_fn(const char*n){return !strcmp(n,"vkGetDeviceBufferMemoryRequirementsKHR")||!strcmp(n,"vkGetDeviceImageMemoryRequirementsKHR")||!strcmp(n,"vkGetDeviceBufferMemoryRequirements")||!strcmp(n,"vkGetDeviceImageMemoryRequirements");}
static VkResult my_EnumerateDeviceExtensionProperties(VkHandle dev,const char*layer,uint32_t*count,VkExtensionProperties*props){
  typedef VkResult (*PFN)(VkHandle,const char*,uint32_t*,VkExtensionProperties*);
  PFN next=(PFN)next_gipa(g_inst,"vkEnumerateDeviceExtensionProperties");
  if(!props){uint32_t n=0;VkResult r=next(dev,layer,&n,NULL);if(r)return r;
    VkExtensionProperties*tmp=malloc(n*sizeof(*tmp));uint32_t m=n;r=next(dev,layer,&m,tmp);
    uint32_t out=0;for(uint32_t i=0;i<m;i++)if(!is_blocked_ext(tmp[i].extensionName))out++;
    free(tmp);*count=out;return r;}
  uint32_t cap=*count;uint32_t n=0;VkResult r=next(dev,layer,&n,NULL);if(r)return r;
  VkExtensionProperties*tmp=malloc(n*sizeof(*tmp));uint32_t m=n;r=next(dev,layer,&m,tmp);
  uint32_t out=0;for(uint32_t i=0;i<m&&out<cap;i++)if(!is_blocked_ext(tmp[i].extensionName))props[out++]=tmp[i];
  uint32_t total=0;for(uint32_t i=0;i<m;i++)if(!is_blocked_ext(tmp[i].extensionName))total++;free(tmp);*count=out;return (total>cap)?5:0;
}
static VkResult my_CreateInstance(const void*info,const void*alloc,VkHandle*inst){
  /* find link info */
  const VkLayerInstanceCreateInfo*ci=(const VkLayerInstanceCreateInfo*)info;
  /* pNext chain: second struct is layer link */
  const void* p=((const struct{uint32_t sType;const void*pNext;}*)info)->pNext;
   while(p){const VkLayerInstanceCreateInfo*l=p;  if(l->sType==47&&l->function==0){next_gipa=(PFN_gipa)l->u.pLayerInfo->pfnNextGetInstanceProcAddr;next_gdpa=(PFN_gdpa)l->u.pLayerInfo->pfnNextGetDeviceProcAddr;((VkLayerInstanceCreateInfo*)l)->u.pLayerInfo=l->u.pLayerInfo->pNext;break;} p=l->pNext;}
  (void)ci;
  typedef VkResult (*PFN)(const void*,const void*,VkHandle*);
   PFN next=(PFN)next_gipa(NULL,"vkCreateInstance"); 
  VkResult r=next(info,alloc,inst); g_inst=*inst; return r;
}
static VkResult my_CreateDevice(VkHandle dev,const void*info,const void*alloc,VkHandle*out){
  const void* p=((const struct{uint32_t sType;const void*pNext;}*)info)->pNext;
  while(p){const VkLayerDeviceCreateInfo*l=p; if(l->sType==48&&l->function==0){next_gipa=(PFN_gipa)l->u.pLayerInfo->pfnNextGetInstanceProcAddr;next_gdpa=(PFN_gdpa)l->u.pLayerInfo->pfnNextGetDeviceProcAddr;((VkLayerDeviceCreateInfo*)l)->u.pLayerInfo=l->u.pLayerInfo->pNext;break;} p=l->pNext;}
  typedef VkResult (*PFN)(VkHandle,const void*,const void*,VkHandle*);
  PFN next=(PFN)next_gipa(g_inst,"vkCreateDevice");
  return next(dev,info,alloc,out);
}
static void* my_GetDeviceProcAddr(VkHandle dev,const char*name){
  if(is_blocked_fn(name))return NULL;
  if(next_gdpa)return next_gdpa(dev,name);
  return NULL;
}
void* vkGetInstanceProcAddr(VkHandle inst,const char*name){
  if(!strcmp(name,"vkGetInstanceProcAddr"))return (void*)vkGetInstanceProcAddr;
  if(!strcmp(name,"vkCreateInstance"))return (void*)my_CreateInstance;
  if(!strcmp(name,"vkCreateDevice"))return (void*)my_CreateDevice;
  if(!strcmp(name,"vkEnumerateDeviceExtensionProperties"))return (void*)my_EnumerateDeviceExtensionProperties;
  if(!strcmp(name,"vkGetDeviceProcAddr"))return (void*)my_GetDeviceProcAddr;
  if(is_blocked_fn(name))return NULL;
  if(next_gipa)return next_gipa(inst,name);
  return NULL;
}
void* vkGetDeviceProcAddr(VkHandle dev,const char*name){return my_GetDeviceProcAddr(dev,name);}
VkResult vkEnumerateInstanceLayerProperties(uint32_t*count,VkLayerProperties*props){
  if(!props){*count=1;return 0;}
  if(*count<1)return 5;
  memset(props,0,sizeof(*props));*count=1;strcpy(props[0].layerName,"VK_LAYER_WINAPP_compat");props[0].specVersion=(1<<22)|(3<<12);props[0].implementationVersion=1;strcpy(props[0].description,"winrun-lab Vulkan compat");
  /* specVersion/description offsets differ; loader reads struct with fields: layerName[256], specVersion, implementationVersion, description[256] */
  return 0;
}
VkResult vkEnumerateInstanceExtensionProperties(const char*layer,uint32_t*count,void*props){(void)layer;(void)props;*count=0;return 0;}
