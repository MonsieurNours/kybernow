// Les deux passes Vulkan de l'agrandissement (kn_enlarge.h), seules et hors
// écran : PyroWave n'existe sur aucun émulateur, elles si
// (apps/android/tests/agrandir/run.sh).
//
//   kn_enlarge_test reçue.rgba W H agrandie.rgba L M netteté
#include "volk.h"

#include "kn_enlarge.h"

#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

#define CHECK(x) \
	do { VkResult r_ = (x); if (r_ != VK_SUCCESS) { fprintf(stderr, "%s : %d\n", #x, int(r_)); return 3; } } while (0)

int main(int argc, char **argv)
{
	if (argc < 8)
		return 1;
	VkExtent2D from = { uint32_t(atoi(argv[2])), uint32_t(atoi(argv[3])) }, to = { uint32_t(atoi(argv[5])), uint32_t(atoi(argv[6])) };
	size_t in_size = size_t(from.width) * from.height * 4, out_size = size_t(to.width) * to.height * 4;
	std::vector<uint8_t> px(in_size);
	FILE *f = fopen(argv[1], "rb");
	if (!f || fread(px.data(), 1, in_size, f) != in_size)
		return 1;
	fclose(f);

	CHECK(volkInitialize());
	VkApplicationInfo app = { VK_STRUCTURE_TYPE_APPLICATION_INFO };
	app.apiVersion = VK_API_VERSION_1_3;
	VkInstanceCreateInfo ii = { VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO };
	ii.pApplicationInfo = &app;
	VkInstance instance;
	CHECK(vkCreateInstance(&ii, nullptr, &instance));
	volkLoadInstance(instance);
	uint32_t n = 1;
	VkPhysicalDevice gpu = VK_NULL_HANDLE;
	vkEnumeratePhysicalDevices(instance, &n, &gpu);
	VkPhysicalDeviceProperties props;
	vkGetPhysicalDeviceProperties(gpu, &props);
	if (props.apiVersion < VK_API_VERSION_1_3)
	{
		fprintf(stderr, "%s : pas de Vulkan 1.3\n", props.deviceName);
		return 2;
	}
	float priority = 1;
	VkDeviceQueueCreateInfo qi = { VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO };
	qi.queueCount = 1;
	qi.pQueuePriorities = &priority;
	VkPhysicalDeviceVulkan13Features f13 = { VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES };
	f13.synchronization2 = f13.dynamicRendering = VK_TRUE;
	VkDeviceCreateInfo di = { VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, &f13 };
	di.queueCreateInfoCount = 1;
	di.pQueueCreateInfos = &qi;
	VkDevice d;
	CHECK(vkCreateDevice(gpu, &di, nullptr, &d));
	volkLoadDevice(d);
	VkQueue queue;
	vkGetDeviceQueue(d, 0, 0, &queue);

	VkPhysicalDeviceMemoryProperties mp;
	vkGetPhysicalDeviceMemoryProperties(gpu, &mp);
	auto memory = [&](uint32_t bits, VkMemoryPropertyFlags want) {
		for (uint32_t i = 0; i < mp.memoryTypeCount; i++)
			if ((bits & (1u << i)) && (mp.memoryTypes[i].propertyFlags & want) == want)
				return i;
		return 0u;
	};
	auto device_memory = [&](uint32_t bits) { return memory(bits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT); };
	// La cible, l'image de départ et l'arrivée en mémoire lisible. Deux jeux de
	// passes : le second, à l'envers, prouve qu'elles se refont et se rendent.
	VkFormat format = VK_FORMAT_R8G8B8A8_UNORM;
	kn_enlarge::Shaders shaders;
	kn_enlarge::Passes passes;
	auto clock = [] { return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now().time_since_epoch()).count(); };
	double start = clock();
	if (!shaders.create(d, format))
		return 3;
	double made = clock();
	if (!passes.create(shaders, to, from, device_memory))
		return 3;
	printf("nuanceurs : %.1f ms, sur un autre fil ; images : %.1f ms, sur celui de l'image\n", made - start, clock() - made);
	if (!passes.create(shaders, from, to, device_memory) || !passes.ready(from, to))
		return 3;
	VkImageCreateInfo ti = { VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO };
	ti.imageType = VK_IMAGE_TYPE_2D;
	ti.format = format;
	ti.extent = { to.width, to.height, 1 };
	ti.mipLevels = ti.arrayLayers = 1;
	ti.samples = VK_SAMPLE_COUNT_1_BIT;
	ti.usage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
	VkImage image;
	CHECK(vkCreateImage(d, &ti, nullptr, &image));
	VkMemoryRequirements req;
	vkGetImageMemoryRequirements(d, image, &req);
	VkMemoryAllocateInfo ai = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, req.size, device_memory(req.memoryTypeBits) };
	VkDeviceMemory image_memory, buffer_memory;
	CHECK(vkAllocateMemory(d, &ai, nullptr, &image_memory));
	CHECK(vkBindImageMemory(d, image, image_memory, 0));
	VkImageViewCreateInfo vi = { VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO };
	vi.image = image;
	vi.viewType = VK_IMAGE_VIEW_TYPE_2D;
	vi.format = format;
	vi.subresourceRange = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1 };
	VkImageView view;
	CHECK(vkCreateImageView(d, &vi, nullptr, &view));
	VkBufferCreateInfo bi = { VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO };
	bi.size = in_size + out_size;
	bi.usage = VK_BUFFER_USAGE_TRANSFER_SRC_BIT | VK_BUFFER_USAGE_TRANSFER_DST_BIT;
	VkBuffer buffer;
	CHECK(vkCreateBuffer(d, &bi, nullptr, &buffer));
	vkGetBufferMemoryRequirements(d, buffer, &req);
	ai.allocationSize = req.size;
	ai.memoryTypeIndex = memory(req.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
	CHECK(vkAllocateMemory(d, &ai, nullptr, &buffer_memory));
	CHECK(vkBindBufferMemory(d, buffer, buffer_memory, 0));
	uint8_t *map;
	CHECK(vkMapMemory(d, buffer_memory, 0, VK_WHOLE_SIZE, 0, reinterpret_cast<void **>(&map)));
	memcpy(map, px.data(), in_size);

	VkCommandPoolCreateInfo pi = { VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO };
	VkCommandPool pool;
	CHECK(vkCreateCommandPool(d, &pi, nullptr, &pool));
	VkCommandBufferAllocateInfo ca = { VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1 };
	VkCommandBuffer cmd;
	CHECK(vkAllocateCommandBuffers(d, &ca, &cmd));
	VkCommandBufferBeginInfo begin = { VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO };
	vkBeginCommandBuffer(cmd, &begin);
	auto move = [&](VkImage i, VkImageLayout a, VkImageLayout b) {
		VkImageMemoryBarrier2 m = { VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2 };
		m.srcStageMask = m.dstStageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT;
		m.srcAccessMask = VK_ACCESS_2_MEMORY_WRITE_BIT;
		m.dstAccessMask = VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT;
		m.oldLayout = a;
		m.newLayout = b;
		m.image = i;
		m.subresourceRange = vi.subresourceRange;
		VkDependencyInfo dep = { VK_STRUCTURE_TYPE_DEPENDENCY_INFO };
		dep.imageMemoryBarrierCount = 1;
		dep.pImageMemoryBarriers = &m;
		vkCmdPipelineBarrier2(cmd, &dep);
	};
	VkBufferImageCopy copy = {};
	copy.imageSubresource = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1 };
	copy.imageExtent = { from.width, from.height, 1 };
	move(passes.images[0], VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL);
	vkCmdCopyBufferToImage(cmd, buffer, passes.images[0], VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &copy);
	move(passes.images[0], VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
	move(image, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL);
	passes.record(cmd, view, float(atof(argv[7])));
	move(image, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL);
	copy.bufferOffset = in_size;
	copy.imageExtent = { to.width, to.height, 1 };
	vkCmdCopyImageToBuffer(cmd, image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, buffer, 1, &copy);
	vkEndCommandBuffer(cmd);
	VkSubmitInfo si = { VK_STRUCTURE_TYPE_SUBMIT_INFO };
	si.commandBufferCount = 1;
	si.pCommandBuffers = &cmd;
	CHECK(vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE));
	CHECK(vkQueueWaitIdle(queue));
	f = fopen(argv[4], "wb");
	if (!f || fwrite(map + in_size, 1, out_size, f) != out_size)
		return 1;
	fclose(f);
	passes.destroy();
	shaders.destroy();
	printf("%s : %ux%u -> %ux%u\n", props.deviceName, from.width, from.height, to.width, to.height);
	return 0;
}
