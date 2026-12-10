using System.Collections;

namespace eLePhant.eDonkey;

internal class CGapList : SortedList
{
	private uint filesize;

	public CGapList(uint filesize)
	{
		this.filesize = filesize - 1;
		base.Add(0, this.filesize);
	}

	public void Add(uint start, uint end)
	{
		if (end > filesize)
		{
			end = filesize;
		}
		for (int num = Count - 1; num >= 0; num--)
		{
			uint num2 = (uint)GetKey(num);
			uint num3 = (uint)GetByIndex(num);
			if (num2 >= start && num3 <= end)
			{
				RemoveAt(num);
			}
			else if (num2 >= start && num2 <= end)
			{
				end = num3;
				RemoveAt(num);
			}
			else if (num3 <= end && num3 >= start)
			{
				start = num2;
				RemoveAt(num);
			}
			else if (start >= num2 && end <= num3)
			{
				return;
			}
		}
		int num4 = IndexOfValue(start - 1);
		if (num4 != -1)
		{
			start = (uint)GetKey(num4);
			RemoveAt(num4);
		}
		int num5 = IndexOfKey(end + 1);
		if (num5 != -1)
		{
			end = (uint)GetByIndex(num5);
			RemoveAt(num5);
		}
		base.Add(start, end);
	}

	public void Fill(uint start, uint end)
	{
		if (end > filesize)
		{
			end = filesize;
		}
		for (int num = Count - 1; num >= 0; num--)
		{
			uint num2 = (uint)GetKey(num);
			uint num3 = (uint)GetByIndex(num);
			if (num2 >= start && num3 <= end)
			{
				RemoveAt(num);
			}
			else if (num2 >= start && num2 <= end)
			{
				RemoveAt(num);
				base.Add(end + 1, num3);
			}
			else if (num3 <= end && num3 >= start)
			{
				RemoveAt(num);
				base.Add(num2, start - 1);
			}
			else if (start >= num2 && end <= num3)
			{
				RemoveAt(num);
				base.Add(num2, start - 1);
				base.Add(end + 1, num3);
				break;
			}
		}
	}

	public uint RemainingBytes()
	{
		uint num = 0u;
		for (int i = 0; i != Count; i++)
		{
			num += (uint)GetByIndex(i) - (uint)GetKey(i) + 1;
		}
		return num;
	}
}
