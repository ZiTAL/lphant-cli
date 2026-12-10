using System;
using System.Collections;

namespace eLePhant.Classes;

internal class HexConvert
{
	private class ArrayManager
	{
		private class Buffer
		{
			public char[] _charBuffer;

			public int _offset;

			public int _size;

			public Buffer(char[] buffer, int offset, int size)
			{
				_charBuffer = buffer;
				_offset = offset;
				_size = size;
			}
		}

		private Queue _BufferQueue;

		private int _offset;

		private Buffer _CurrentBuffer;

		private Queue BufferQueue
		{
			get
			{
				if (_BufferQueue == null)
				{
					_BufferQueue = new Queue();
				}
				return _BufferQueue;
			}
			set
			{
				_BufferQueue = value;
			}
		}

		private int Offset
		{
			get
			{
				return _offset;
			}
			set
			{
				_offset = value;
			}
		}

		internal char[] CurrentBuffer
		{
			get
			{
				if (_CurrentBuffer != null)
				{
					return _CurrentBuffer._charBuffer;
				}
				return null;
			}
		}

		internal int CurrentBufferOffset
		{
			get
			{
				if (_CurrentBuffer != null)
				{
					return _CurrentBuffer._offset;
				}
				return 0;
			}
		}

		internal int CurrentBufferLength
		{
			get
			{
				if (_CurrentBuffer != null)
				{
					return _CurrentBuffer._size;
				}
				return 0;
			}
		}

		internal int Length
		{
			get
			{
				int num = 0;
				if (_CurrentBuffer != null)
				{
					num += _CurrentBuffer._size - _CurrentBuffer._offset;
				}
				IEnumerator enumerator = BufferQueue.GetEnumerator();
				while (enumerator.MoveNext())
				{
					Buffer buffer = (Buffer)enumerator.Current;
					num += buffer._size - buffer._offset;
				}
				return num;
			}
		}

		internal char this[int index]
		{
			get
			{
				char result = '\0';
				if (_CurrentBuffer == null)
				{
					if (BufferQueue.Count <= 0)
					{
						return result;
					}
					_CurrentBuffer = (Buffer)BufferQueue.Dequeue();
				}
				if (_CurrentBuffer._offset + index - Offset >= _CurrentBuffer._size)
				{
					Offset = index;
					_CurrentBuffer = ((BufferQueue.Count > 0) ? ((Buffer)BufferQueue.Dequeue()) : null);
				}
				if (_CurrentBuffer != null)
				{
					result = _CurrentBuffer._charBuffer[_CurrentBuffer._offset + (index - Offset)];
				}
				return result;
			}
		}

		internal void Append(char[] buffer, int offset, int size)
		{
			BufferQueue.Enqueue(new Buffer(buffer, offset, size));
		}

		internal void CleanUp(int internalBufferOffset)
		{
			if (_CurrentBuffer != null)
			{
				_CurrentBuffer._offset += internalBufferOffset - Offset;
				Offset = 0;
			}
		}

		internal void Refresh()
		{
			BufferQueue = new Queue();
			_CurrentBuffer = null;
			_offset = 0;
		}

		internal ArrayManager()
		{
			BufferQueue = null;
			_offset = 0;
			_CurrentBuffer = null;
		}
	}

	private class BinHexEncoder
	{
		private const string s_hexDigits = "0123456789ABCDEF";

		internal static string EncodeToBinHex(byte value)
		{
			return new string(new char[2]
			{
				"0123456789ABCDEF"[value >> 4],
				"0123456789ABCDEF"[value & 0xF]
			}, 0, 2);
		}

		internal static string EncodeToBinHex(byte[] inArray, int offsetIn, int count)
		{
			if (inArray == null)
			{
				throw new ArgumentNullException("inArray");
			}
			if (0 > offsetIn)
			{
				throw new ArgumentOutOfRangeException("offsetIn");
			}
			if (0 > count)
			{
				throw new ArgumentOutOfRangeException("count");
			}
			if (count > inArray.Length - offsetIn)
			{
				throw new ArgumentException("count > inArray.Length - offsetIn");
			}
			char[] array = new char[2 * count];
			int length = EncodeToBinHex(inArray, offsetIn, count, array);
			return new string(array, 0, length);
		}

		private static int EncodeToBinHex(byte[] inArray, int offsetIn, int count, char[] outArray)
		{
			int num = 0;
			int num2 = 0;
			int num3 = outArray.Length;
			for (int i = 0; i < count; i++)
			{
				byte b = inArray[offsetIn++];
				outArray[num++] = "0123456789ABCDEF"[b >> 4];
				if (num == num3)
				{
					break;
				}
				outArray[num++] = "0123456789ABCDEF"[b & 0xF];
				if (num == num3)
				{
					break;
				}
			}
			return num - num2;
		}
	}

	private class BinHexDecoder
	{
		private ArrayManager _charBuffer = new ArrayManager();

		private bool _HighNibblePresent = false;

		private byte _highHalfByte = 0;

		internal int BitsFilled
		{
			get
			{
				if (!_HighNibblePresent)
				{
					return 0;
				}
				return 4;
			}
		}

		internal byte[] DecodeBinHex(char[] inArray, int offset, bool flush)
		{
			int num = inArray.Length;
			byte[] array = new byte[(num - offset + 1) / 2];
			int num2 = DecodeBinHex(inArray, offset, inArray.Length, array, 0, array.Length, flush);
			if (num2 != array.Length)
			{
				byte[] array2 = new byte[num2];
				Array.Copy(array, array2, num2);
				array = array2;
			}
			return array;
		}

		internal int DecodeBinHex(char[] inArray, int offset, int inLength, byte[] outArray, int offsetOut, int countOut, bool flush)
		{
			if (0 > offset)
			{
				throw new ArgumentOutOfRangeException("offset");
			}
			if (0 > offsetOut)
			{
				throw new ArgumentOutOfRangeException("offsetOut");
			}
			int num = ((inArray != null) ? inArray.Length : 0);
			if (num < inLength)
			{
				throw new ArgumentOutOfRangeException("inLength");
			}
			int num2 = outArray.Length;
			if (num2 < countOut + offsetOut)
			{
				throw new ArgumentOutOfRangeException("offsetOut");
			}
			int num3 = inLength - offset;
			if (flush)
			{
				_charBuffer.Refresh();
			}
			if (num3 > 0)
			{
				_charBuffer.Append(inArray, offset, inLength);
			}
			if (_charBuffer.Length == 0 || countOut == 0)
			{
				return 0;
			}
			countOut += offsetOut;
			byte b = 0;
			int length = _charBuffer.Length;
			int num4 = offsetOut;
			int num5 = 0;
			do
			{
				char c = _charBuffer[num5++];
				if (c >= 'a' && c <= 'f')
				{
					b = (byte)(10 + c - 97);
				}
				else if (c >= 'A' && c <= 'F')
				{
					b = (byte)(10 + c - 65);
				}
				else if (c >= '0' && c <= '9')
				{
					b = (byte)(c - 48);
				}
				else if (char.IsWhiteSpace(c))
				{
					continue;
				}
				if (_HighNibblePresent)
				{
					outArray[num4++] = (byte)((_highHalfByte << 4) + b);
					_HighNibblePresent = false;
					if (num4 == countOut)
					{
						break;
					}
				}
				else
				{
					_highHalfByte = b;
					_HighNibblePresent = true;
				}
			}
			while (num5 < length);
			_charBuffer.CleanUp(num5);
			return num4 - offsetOut;
		}

		internal void Flush()
		{
			if (_charBuffer != null)
			{
				_charBuffer.Refresh();
			}
			_HighNibblePresent = false;
		}
	}

	public static string ToBinHex(byte[] inArray)
	{
		return BinHexEncoder.EncodeToBinHex(inArray, 0, inArray.Length);
	}

	public static string ToBinHex(byte value)
	{
		return BinHexEncoder.EncodeToBinHex(value);
	}

	public static byte[] FromBinHex(string inArray)
	{
		BinHexDecoder binHexDecoder = new BinHexDecoder();
		return binHexDecoder.DecodeBinHex(inArray.ToCharArray(), 0, flush: true);
	}
}
